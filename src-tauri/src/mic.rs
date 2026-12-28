//! Tangkap mikrofon dengan `cpal`, lalu ubah ke mono 16 kHz 16-bit PCM.
//!
//! Mikrofon di Windows biasanya memberi 44,1 atau 48 kHz, stereo, float. Wake word (sherpa-onnx)
//! dan Gemini Live sama-sama butuh 16 kHz mono i16, jadi konversinya dilakukan di sini.
//!
//! Catatan Rust: `cpal::Stream` di Windows tidak boleh dipindah ke thread lain (`!Send`),
//! jadi simpan `Mic` di thread yang membuatnya. Audio dikirim lewat channel (`mpsc`),
//! mirip antrean job di Laravel: callback mic sebagai produsen, kode Anda sebagai konsumen.

use std::f32::consts::PI;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::Sender;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};

/// Laju sampel keluaran (Hz), sesuai kebutuhan model wake word dan input Gemini Live.
pub const TARGET_RATE: u32 = 16_000;

/// Mikrofon yang sedang merekam. Rekaman berhenti saat nilai ini di-drop.
pub struct Mic {
    _stream: cpal::Stream,
    pub device_name: String,
    pub input_rate: u32,
    pub channels: u16,
    /// Jumlah error stream (misalnya buffer overrun karena CPU sibuk) sejak mic dimulai.
    pub errors: Arc<AtomicU32>,
}

/// Nama semua perangkat input, untuk dipilih lewat pengaturan.
pub fn list_input_devices() -> Result<Vec<String>, String> {
    let host = cpal::default_host();
    let devices = host.input_devices().map_err(|e| e.to_string())?;
    Ok(devices.map(|d| device_name(&d)).collect())
}

fn device_name(device: &cpal::Device) -> String {
    device
        .description()
        .map(|d| d.to_string())
        .unwrap_or_else(|_| "(tanpa nama)".into())
}

/// Mulai merekam. `device` berisi potongan nama perangkat (tidak peka huruf besar);
/// `None` berarti mikrofon default Windows. Setiap potongan audio 16 kHz mono dikirim ke `tx`.
pub fn start(device: Option<&str>, tx: Sender<Vec<i16>>) -> Result<Mic, String> {
    let host = cpal::default_host();
    let device = match device {
        None => host
            .default_input_device()
            .ok_or("Tidak ada mikrofon default di Windows")?,
        Some(wanted) => {
            let wanted = wanted.to_lowercase();
            host.input_devices()
                .map_err(|e| e.to_string())?
                .find(|d| device_name(d).to_lowercase().contains(&wanted))
                .ok_or_else(|| format!("Mikrofon yang namanya memuat \"{wanted}\" tidak ditemukan"))?
        }
    };

    let config = device.default_input_config().map_err(|e| e.to_string())?;
    let input_rate = config.sample_rate();
    let channels = config.channels();
    let format = config.sample_format();
    let stream_config: cpal::StreamConfig = config.into();
    let errors = Arc::new(AtomicU32::new(0));

    // `match` per format sampel: callback cpal bersifat generik, jadi tiap format
    // perlu dibuat terpisah. Semuanya diubah ke f32 dulu di `build`.
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, &stream_config, tx, errors.clone()),
        SampleFormat::I16 => build::<i16>(&device, &stream_config, tx, errors.clone()),
        SampleFormat::I32 => build::<i32>(&device, &stream_config, tx, errors.clone()),
        SampleFormat::U16 => build::<u16>(&device, &stream_config, tx, errors.clone()),
        other => return Err(format!("Format sampel mikrofon tidak didukung: {other}")),
    }?;
    stream.play().map_err(|e| e.to_string())?;

    Ok(Mic {
        _stream: stream,
        device_name: device_name(&device),
        input_rate,
        channels,
        errors,
    })
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    tx: Sender<Vec<i16>>,
    errors: Arc<AtomicU32>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    let mut resampler = Resampler::new(config.sample_rate, TARGET_RATE);
    let mut mono = Vec::new();

    device
        .build_input_stream(
            config.clone(),
            // Callback ini dipanggil di thread audio. Jangan lakukan kerja berat di sini.
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                mono.clear();
                mono.extend(data.chunks(channels).map(|frame| {
                    frame.iter().map(|&s| f32::from_sample(s)).sum::<f32>() / channels as f32
                }));
                let out = resampler.process(&mono);
                if !out.is_empty() {
                    // Gagal kirim = penerima sudah ditutup; cukup abaikan.
                    let _ = tx.send(out);
                }
            },
            move |err| {
                let n = errors.fetch_add(1, Ordering::Relaxed) + 1;
                if err.kind() != cpal::ErrorKind::Xrun {
                    eprintln!("[mic] error stream: {err}");
                } else if n == 1 || n % 50 == 0 {
                    // Potongan audio terlewat karena komputer sibuk. Tidak fatal, jadi log-nya dijarangkan.
                    eprintln!("[mic] audio sempat terlewat, total {n} kali (komputer sibuk)");
                }
            },
            None,
        )
        .map_err(|e| e.to_string())
}

/// Ubah laju sampel secara streaming: filter low-pass (FIR windowed-sinc) supaya suara di atas
/// 8 kHz tidak "terlipat" jadi derau, lalu interpolasi linear ke laju tujuan.
pub struct Resampler {
    /// Berapa sampel input per satu sampel output (misalnya 48000/16000 = 3).
    step: f64,
    taps: Vec<f32>,
    history: Vec<f32>,
    pos: usize,
    last: f32,
    t: f64,
}

impl Resampler {
    pub fn new(input_rate: u32, output_rate: u32) -> Self {
        let step = input_rate as f64 / output_rate as f64;
        let taps = if input_rate > output_rate {
            lowpass_taps(0.45 * output_rate as f32 / input_rate as f32, 63)
        } else {
            vec![1.0]
        };
        Self {
            step,
            history: vec![0.0; taps.len()],
            taps,
            pos: 0,
            last: 0.0,
            t: 0.0,
        }
    }

    /// Masukkan sampel mono f32 (-1..1), keluarkan sampel i16 pada laju tujuan.
    pub fn process(&mut self, input: &[f32]) -> Vec<i16> {
        let mut out = Vec::with_capacity((input.len() as f64 / self.step) as usize + 1);
        let n = self.taps.len();
        for &x in input {
            self.history[self.pos] = x;
            self.pos = (self.pos + 1) % n;
            // Konvolusi FIR atas riwayat sampel (buffer melingkar).
            let mut y = 0.0;
            for (k, &h) in self.taps.iter().enumerate() {
                y += h * self.history[(self.pos + k) % n];
            }
            // Keluarkan sampel yang posisinya jatuh di antara `last` dan `y`.
            while self.t < 1.0 {
                let v = self.last + (y - self.last) * self.t as f32;
                out.push((v.clamp(-1.0, 1.0) * i16::MAX as f32) as i16);
                self.t += self.step;
            }
            self.t -= 1.0;
            self.last = y;
        }
        out
    }
}

/// Koefisien filter low-pass. `cutoff` dalam siklus per sampel (0..0,5).
fn lowpass_taps(cutoff: f32, len: usize) -> Vec<f32> {
    let m = (len - 1) as f32;
    let mut taps: Vec<f32> = (0..len)
        .map(|i| {
            let x = i as f32 - m / 2.0;
            let sinc = if x == 0.0 {
                2.0 * cutoff
            } else {
                (2.0 * PI * cutoff * x).sin() / (PI * x)
            };
            let hamming = 0.54 - 0.46 * (2.0 * PI * i as f32 / m).cos();
            sinc * hamming
        })
        .collect();
    let sum: f32 = taps.iter().sum();
    taps.iter_mut().for_each(|t| *t /= sum);
    taps
}

/// Tingkat suara (RMS) potongan audio dalam dBFS. 0 = maksimum, sekitar -60 = hening.
pub fn level_dbfs(pcm: &[i16]) -> f32 {
    if pcm.is_empty() {
        return -96.0;
    }
    let mean_sq = pcm.iter().map(|&s| (s as f32 / 32768.0).powi(2)).sum::<f32>() / pcm.len() as f32;
    (10.0 * mean_sq.max(1e-10).log10()).max(-96.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, rate: u32, secs: f32) -> Vec<f32> {
        (0..(rate as f32 * secs) as usize)
            .map(|i| 0.5 * (2.0 * PI * freq * i as f32 / rate as f32).sin())
            .collect()
    }

    #[test]
    fn jumlah_sampel_sesuai_laju_tujuan() {
        for rate in [16_000, 44_100, 48_000] {
            let mut r = Resampler::new(rate, TARGET_RATE);
            // Proses dalam potongan kecil seperti callback mic.
            let out: usize = sine(440.0, rate, 1.0).chunks(480).map(|c| r.process(c).len()).sum();
            assert!((out as i32 - 16_000).abs() <= 2, "{rate} Hz -> {out} sampel");
        }
    }

    #[test]
    fn suara_bicara_lolos_dan_nada_tinggi_diredam() {
        let mut r = Resampler::new(48_000, TARGET_RATE);
        let pass = r.process(&sine(1_000.0, 48_000, 0.5));
        let mut r = Resampler::new(48_000, TARGET_RATE);
        let stop = r.process(&sine(12_000.0, 48_000, 0.5));
        // Lewati bagian awal (filter masih "memanaskan" riwayat).
        let pass_db = level_dbfs(&pass[200..]);
        let stop_db = level_dbfs(&stop[200..]);
        assert!(pass_db > -10.0, "1 kHz: {pass_db} dBFS");
        assert!(stop_db < pass_db - 30.0, "12 kHz: {stop_db} dBFS vs {pass_db}");
    }
}
