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
use cpal::{FromSample, SampleFormat, SizedSample};

use crate::mic::Resampler;

#[derive(Clone)]
pub struct Antrean {
    inner: Arc<Mutex<Isi>>,
}

struct Isi {
    sampel: VecDeque<f32>,
    /// Laju sampel perangkat output.
    rate_output: u32,
    /// Resampler untuk laju input terakhir (disimpan supaya sambungan antar potongan mulus).
    resampler: Option<(u32, Resampler)>,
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
                rate_output,
                resampler: None,
                terakhir_bunyi: None,
                masuk_total: 0,
                keluar_total: 0,
            })),
        }
    }

    /// Tambahkan audio PCM 16-bit mono pada laju `rate` (Hz).
    pub fn tambah_pcm(&self, pcm: &[i16], rate: u32) {
        let mut isi = self.inner.lock().unwrap();
        let rate_output = isi.rate_output;
        if isi.resampler.as_ref().is_none_or(|(r, _)| *r != rate) {
            isi.resampler = Some((rate, Resampler::new(rate, rate_output)));
        }
        let float: Vec<f32> = pcm.iter().map(|&s| s as f32 / 32768.0).collect();
        let hasil = isi.resampler.as_mut().unwrap().1.process(&float);
        isi.masuk_total += hasil.len() as u64;
        isi.sampel.extend(hasil.iter().map(|&s| s as f32 / 32768.0));
    }

    /// Hentikan semua audio yang belum diputar (misalnya saat AI disela).
    pub fn kosongkan(&self) {
        let mut isi = self.inner.lock().unwrap();
        isi.sampel.clear();
        isi.resampler = None;
        // Audio yang dibuang tidak akan pernah diputar: jam masuk dimundurkan ke posisi putar.
        isi.masuk_total = isi.keluar_total;
    }

    /// Posisi (detik) di ujung antrean: audio yang ditambahkan sekarang akan mulai terdengar di posisi ini.
    pub fn posisi_masuk(&self) -> f64 {
        let isi = self.inner.lock().unwrap();
        isi.masuk_total as f64 / isi.rate_output as f64
    }

    /// Posisi (detik) audio yang sedang diputar.
    pub fn posisi_putar(&self) -> f64 {
        let isi = self.inner.lock().unwrap();
        isi.keluar_total as f64 / isi.rate_output as f64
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
        let mut isi = self.inner.lock().unwrap();
        let rate = isi.rate_output as f32;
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
        isi.masuk_total += buf.len() as u64;
        isi.sampel.extend(buf);
    }

    /// Sisa audio di antrean, dalam detik.
    pub fn sisa_detik(&self) -> f32 {
        let isi = self.inner.lock().unwrap();
        isi.sampel.len() as f32 / isi.rate_output as f32
    }
}

/// Speaker yang sedang aktif. Pemutaran berhenti saat nilai ini di-drop.
pub struct Speaker {
    _stream: cpal::Stream,
    pub antrean: Antrean,
    pub device_name: String,
    pub rate: u32,
    pub channels: u16,
}

pub fn start() -> Result<Speaker, String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("Tidak ada speaker/headphone default di Windows")?;
    let device_name = device.description().map(|d| d.to_string()).unwrap_or_else(|_| "(tanpa nama)".into());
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
    Ok(Speaker { _stream: stream, antrean, device_name, rate, channels })
}

fn build<T>(device: &cpal::Device, config: &cpal::StreamConfig, antrean: Antrean) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    device
        .build_output_stream(
            config.clone(),
            // Thread audio: jangan menunggu kunci. Kalau antrean sedang dipakai, putar hening dulu.
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                let mut isi = antrean.inner.try_lock().ok();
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
