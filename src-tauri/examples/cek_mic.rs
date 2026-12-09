//! Diagnosis mikrofon: rekam beberapa detik audio mentah (sebelum konversi), lalu bandingkan kanal.
//!
//!   cargo run --example cek_mic            rekam 5 detik dari mic default
//!   cargo run --example cek_mic -- 10      rekam 10 detik
//!
//! Gunanya: sebagian mic laptop (array 2 mic) memberi kanal kiri dan kanan yang berlawanan fase.
//! Kalau dirata-rata, suara saling meniadakan. Korelasi mendekati -1 menandakan masalah itu.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

fn main() {
    let detik: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(5);
    let host = cpal::default_host();
    let device = host.default_input_device().expect("tidak ada mic default");
    let config = device.default_input_config().expect("config mic");
    let channels = config.channels() as usize;
    println!("Mic: {} | {:?}", device.description().map(|d| d.to_string()).unwrap_or_default(), config);
    if config.sample_format() != cpal::SampleFormat::F32 {
        println!("Format bukan f32 ({}), diagnosis ini hanya untuk f32.", config.sample_format());
        return;
    }

    let data: Arc<Mutex<Vec<f32>>> = Arc::default();
    let d = data.clone();
    let stream = device
        .build_input_stream(
            config.into(),
            move |x: &[f32], _: &cpal::InputCallbackInfo| d.lock().unwrap().extend_from_slice(x),
            |e| eprintln!("error: {e}"),
            None,
        )
        .expect("stream");
    stream.play().unwrap();
    println!("Merekam {detik} detik... (bicaralah, misalnya \"hey tutor\")");
    std::thread::sleep(Duration::from_secs(detik));
    drop(stream);

    let data = data.lock().unwrap();
    let frames = data.len() / channels;
    let db = |v: f64| 10.0 * (v.max(1e-12)).log10();
    let mut sum_sq = vec![0f64; channels];
    let mut mono_sq = 0f64;
    for f in data.chunks(channels) {
        let mut m = 0f64;
        for (c, &s) in f.iter().enumerate() {
            sum_sq[c] += (s as f64).powi(2);
            m += s as f64;
        }
        mono_sq += (m / channels as f64).powi(2);
    }
    for (c, s) in sum_sq.iter().enumerate() {
        println!("  kanal {c}: {:6.1} dBFS", db(s / frames as f64));
    }
    println!("  rata-rata semua kanal (yang dipakai sekarang): {:6.1} dBFS", db(mono_sq / frames as f64));
    if channels >= 2 {
        let (mut lr, mut ll, mut rr) = (0f64, 0f64, 0f64);
        for f in data.chunks(channels) {
            lr += f[0] as f64 * f[1] as f64;
            ll += (f[0] as f64).powi(2);
            rr += (f[1] as f64).powi(2);
        }
        let korelasi = lr / (ll.sqrt() * rr.sqrt()).max(1e-12);
        println!("  korelasi kanal 0 dan 1: {korelasi:.3}  (mendekati -1 = saling meniadakan, mendekati +1 = aman)");
    }
    let puncak = data.iter().fold(0f32, |a, &s| a.max(s.abs()));
    println!("  puncak: {:6.1} dBFS", 20.0 * (puncak.max(1e-9) as f64).log10());
}
