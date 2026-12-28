//! Putar audio jawaban AI (PCM 16-bit, biasanya 24 kHz mono) lewat speaker/headphone default.
//!
//! Audio masuk ke sebuah antrean (`Antrean`). Callback output `cpal` mengambil sampel dari
//! antrean itu; kalau kosong, yang diputar hening. Antrean bisa dikosongkan kapan saja,
//! misalnya saat pengguna memotong jawaban AI.
//!
//! Catatan Rust: seperti mic, `cpal::Stream` tidak boleh pindah thread, jadi `Speaker`
//! disimpan di thread yang membuatnya. `Antrean` boleh dibagikan ke thread lain (`Clone`
//! hanya menyalin pointer `Arc`, isinya tetap satu).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::device_description::DeviceType;
use cpal::{FromSample, SampleFormat, SizedSample};

use crate::mic::Resampler;

#[derive(Clone)]
pub struct Antrean {
    inner: Arc<Mutex<Isi>>,
    /// Resampler untuk laju input terakhir (disimpan supaya sambungan antar potongan mulus).
    /// Kuncinya terpisah dari `inner`: resampling cukup lama, dan callback audio tidak boleh ikut menunggu.
    /// Urutan mengunci selalu `resampler` dulu, baru `inner`.
    resampler: Arc<Mutex<Option<(u32, Resampler)>>>,
    /// Laju sampel perangkat output.
    rate_output: u32,
}

struct Isi {
    sampel: VecDeque<f32>,
    /// Kapan terakhir kali callback memutar sampel yang bukan hening.
    terakhir_bunyi: Option<Instant>,
    /// Jumlah sampel yang pernah masuk antrean / sudah diputar, sejak speaker dibuat. Dipakai sebagai
    /// "jam" audio: posisi teks (saat potongan transkrip datang) dibandingkan dengan posisi yang sedang diputar.
    masuk_total: u64,
    keluar_total: u64,
}

impl Antrean {
    fn baru(rate_output: u32) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Isi {
                sampel: VecDeque::new(),
                terakhir_bunyi: None,
                masuk_total: 0,
                keluar_total: 0,
            })),
            resampler: Arc::default(),
            rate_output,
        }
    }

    /// Tambahkan audio PCM 16-bit mono pada laju `rate` (Hz).
    pub fn tambah_pcm(&self, pcm: &[i16], rate: u32) {
        let mut resampler = self.resampler.lock().unwrap();
        if resampler.as_ref().is_none_or(|(r, _)| *r != rate) {
            *resampler = Some((rate, Resampler::new(rate, self.rate_output)));
        }
        let float: Vec<f32> = pcm.iter().map(|&s| s as f32 / 32768.0).collect();
        let hasil: Vec<f32> = resampler.as_mut().unwrap().1.process(&float).iter().map(|&s| s as f32 / 32768.0).collect();
        // Antrean baru dikunci setelah semuanya siap, jadi hanya sebentar.
        let mut isi = self.inner.lock().unwrap();
        isi.masuk_total += hasil.len() as u64;
        isi.sampel.extend(hasil);
    }

    /// Hentikan semua audio yang belum diputar (misalnya saat AI disela).
    pub fn kosongkan(&self) {
        let mut resampler = self.resampler.lock().unwrap();
        *resampler = None;
        let mut isi = self.inner.lock().unwrap();
        isi.sampel.clear();
        // Audio yang dibuang tidak akan pernah diputar: jam masuk dimundurkan ke posisi putar.
        isi.masuk_total = isi.keluar_total;
    }

    /// Posisi (detik) di ujung antrean: audio yang ditambahkan sekarang akan mulai terdengar di posisi ini.
    pub fn posisi_masuk(&self) -> f64 {
        let isi = self.inner.lock().unwrap();
        isi.masuk_total as f64 / self.rate_output as f64
    }

    /// Posisi (detik) audio yang sedang diputar.
    pub fn posisi_putar(&self) -> f64 {
        let isi = self.inner.lock().unwrap();
        isi.keluar_total as f64 / self.rate_output as f64
    }

    /// Apakah AI sedang bersuara: antrean belum habis, atau baru habis kurang dari `ekor` lalu
    /// (sisa di buffer perangkat dan gema ruangan masih terdengar).
    pub fn sedang_bunyi(&self, ekor: Duration) -> bool {
        let isi = self.inner.lock().unwrap();
        !isi.sampel.is_empty() || isi.terakhir_bunyi.is_some_and(|t| t.elapsed() < ekor)
    }

    /// Tambahkan bunyi pendek (misalnya "ding"): nada-nada berurutan, masing-masing ±0,3 detik,
    /// berjarak 0,12 detik. Dibuat langsung di laju perangkat, tanpa file audio.
    pub fn nada(&self, frekuensi: &[f32]) {
        let rate = self.rate_output as f32;
        let jarak = (0.12 * rate) as usize;
        let durasi = (0.3 * rate) as usize;
        let mut buf = vec![0f32; jarak * frekuensi.len().saturating_sub(1) + durasi];
        for (i, &f) in frekuensi.iter().enumerate() {
            for n in 0..durasi {
                let t = n as f32 / rate;
                // Naik cepat (10 ms), lalu meluruh eksponensial.
                let amp = if t < 0.01 { 0.25 * t / 0.01 } else { 0.25 * (-(t - 0.01) * 28.0).exp() };
                buf[i * jarak + n] += amp * (std::f32::consts::TAU * f * t).sin();
            }
        }
        let mut isi = self.inner.lock().unwrap();
        isi.masuk_total += buf.len() as u64;
        isi.sampel.extend(buf);
    }

    /// Sisa audio di antrean, dalam detik.
    pub fn sisa_detik(&self) -> f32 {
        let isi = self.inner.lock().unwrap();
        isi.sampel.len() as f32 / self.rate_output as f32
    }
}

/// Speaker yang sedang aktif. Pemutaran berhenti saat nilai ini di-drop.
pub struct Speaker {
    _stream: cpal::Stream,
    pub antrean: Antrean,
    pub device_name: String,
    /// Keluarannya dipakai di telinga, jadi suara AI tidak bocor ke mikrofon.
    pub di_telinga: bool,
    pub rate: u32,
    pub channels: u16,
}

/// Jenis perangkat menurut Windows. Yang tidak dikenal (HDMI, S/PDIF, virtual) dianggap speaker: lebih aman, karena
/// suara AI yang bocor ke mic membuat Gemini memotong ucapannya sendiri.
fn di_telinga(jenis: DeviceType) -> bool {
    matches!(jenis, DeviceType::Headphones | DeviceType::Headset | DeviceType::Earpiece | DeviceType::Handset | DeviceType::HearingAid)
}

pub fn start() -> Result<Speaker, String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("Tidak ada speaker/headphone default di Windows")?;
    let ket = device.description().ok();
    let device_name = ket.as_ref().map(|d| d.to_string()).unwrap_or_else(|| "(tanpa nama)".into());
    let di_telinga = ket.is_some_and(|d| di_telinga(d.device_type()));
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let rate = config.sample_rate();
    let channels = config.channels();
    let format = config.sample_format();
    let stream_config: cpal::StreamConfig = config.into();
    let antrean = Antrean::baru(rate);

    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, &stream_config, antrean.clone()),
        SampleFormat::I16 => build::<i16>(&device, &stream_config, antrean.clone()),
        SampleFormat::I32 => build::<i32>(&device, &stream_config, antrean.clone()),
        SampleFormat::U16 => build::<u16>(&device, &stream_config, antrean.clone()),
        other => return Err(format!("Format sampel speaker tidak didukung: {other}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Speaker { _stream: stream, antrean, device_name, di_telinga, rate, channels })
}

fn build<T>(device: &cpal::Device, config: &cpal::StreamConfig, antrean: Antrean) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    device
        .build_output_stream(
            config.clone(),
            // Menunggu kunci di sini aman karena pemakai lain hanya memegangnya sebentar. Dulu memakai `try_lock` dan memutar
            // hening kalau gagal: hasilnya ±1 lubang 10 ms per detik di tengah suara AI (diukur 2026-12-28).
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                let mut isi = antrean.inner.lock().ok();
                let mut ada_bunyi = false;
                let mut diputar = 0u64;
                for frame in data.chunks_mut(channels) {
                    let s = match isi.as_mut().and_then(|i| i.sampel.pop_front()) {
                        Some(s) => {
                            diputar += 1;
                            s
                        }
                        None => 0.0,
                    };
                    ada_bunyi |= s != 0.0;
                    // Audio mono disalin ke semua kanal (kiri dan kanan).
                    frame.fill(T::from_sample(s));
                }
                if let Some(i) = isi.as_mut() {
                    i.keluar_total += diputar;
                    if ada_bunyi {
                        i.terakhir_bunyi = Some(Instant::now());
                    }
                }
            },
            |err| eprintln!("[speaker] error stream: {err}"),
            None,
        )
        .map_err(|e| e.to_string())
}
