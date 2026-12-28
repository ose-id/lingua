//! Tes langkah 3: sambungan ke Gemini Live tanpa mikrofon.
//!
//! Jalankan dari folder `src-tauri` (butuh GEMINI_API_KEY di ../.env):
//!   cargo run --example tes_gemini                         kirim teks, putar jawaban suara
//!   cargo run --example tes_gemini -- --teks "Hi, how are you?"   (--teks boleh diulang: beberapa giliran)
//!   cargo run --example tes_gemini -- --wav file.wav       kirim audio WAV 16 kHz, cek transkrip
//!
//! Opsi: --model <nama> (default gemini-4-live), --suara <nama> (default Kore), --diam (tanpa log server),
//!       --tanpa-terjemahan (tanpa tool terjemahan), --tanpa-koreksi (tanpa tool koreksi),
//!       --tunggu <detik> (setelah giliran terakhir tetap mendengarkan: cek apakah AI bicara sendiri lagi)

use std::path::Path;
use std::time::{Duration, Instant};

use tutor_bahasa_lib::gemini::{self, Kabar, KonfigSesi, Sesi};
use tutor_bahasa_lib::speaker;

fn main() {
    if let Err(e) = jalankan() {
        eprintln!("\nGAGAL: {e}");
        std::process::exit(1);
    }
}

fn jalankan() -> Result<(), String> {
    let mut teks: Vec<String> = Vec::new();
    let mut wav: Option<String> = None;
    let mut model = "gemini-4-live".to_string();
    let mut suara = "Kore".to_string();
    let mut verbose = true;
    let mut terjemahan: Option<String> = Some("Indonesian".into());
    let mut koreksi: Option<String> = Some("Indonesian".into());
    let mut tunggu: u64 = 0;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut nilai = || args.next().ok_or(format!("{a} butuh nilai"));
        match a.as_str() {
            "--teks" => teks.push(nilai()?),
            "--wav" => wav = Some(nilai()?),
            "--model" => model = nilai()?,
            "--suara" => suara = nilai()?,
            "--diam" => verbose = false,
            "--tanpa-terjemahan" => terjemahan = None,
            "--tanpa-koreksi" => koreksi = None,
            "--tunggu" => tunggu = nilai()?.parse().map_err(|_| "--tunggu butuh angka detik")?,
            lain => return Err(format!("Opsi tidak dikenal: {lain}")),
        }
    }

    if teks.is_empty() {
        teks.push("Hello! Please introduce yourself in one short sentence.".into());
    }
    let mut sisa_teks = teks.into_iter();
    let _ = dotenvy::from_path(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.env"));
    let api_key = std::env::var("GEMINI_API_KEY").unwrap_or_default();

    let spk = speaker::start()?;
    println!("Speaker: {} ({} Hz, {} kanal)", spk.device_name, spk.rate, spk.channels);
    println!("Model: {model}, suara: {suara}");

    let mulai = Instant::now();
    let sesi = Sesi::buka(
        KonfigSesi {
            api_key,
            model,
            suara,
            instruksi: gemini::instruksi_tutor("English", "B1", terjemahan.as_deref(), koreksi.as_deref()),
            terjemahan: terjemahan.clone(),
            koreksi: koreksi.clone(),
            verbose,
        },
        spk.antrean.clone(),
    );

    match &wav {
        None => {
            let t = sisa_teks.next().unwrap();
            println!("Kirim teks: \"{t}\"");
            sesi.kirim_teks(&t);
        }
        Some(path) => kirim_wav(&sesi, path)?,
    }

    // Tunggu jawaban sampai giliran AI selesai dan audionya habis diputar.
    let mut transkrip_pengguna = String::new();
    let mut transkrip_ai = String::new();
    let mut audio_pertama: Option<Duration> = None;
    let mut batas = Instant::now() + Duration::from_secs(60); // per giliran
    let mut batas_tunggu: Option<Instant> = None;
    let mut giliran_tambahan = 0;
    let mut akhir_lalu = 0.0;
    loop {
        if let Some(b) = batas_tunggu {
            if Instant::now() > b {
                println!("Selesai menunggu: {giliran_tambahan} giliran tambahan tanpa diminta.");
                break;
            }
        } else if Instant::now() > batas {
            return Err("Tidak ada jawaban lengkap dalam 60 detik".into());
        }
        if audio_pertama.is_none() && spk.antrean.sisa_detik() > 0.0 {
            audio_pertama = Some(mulai.elapsed());
        }
        match sesi.kabar.recv_timeout(Duration::from_millis(100)) {
            Ok(Kabar::Tersambung) => println!("Tersambung dalam {} ms", mulai.elapsed().as_millis()),
            Ok(Kabar::TranskripPengguna(t)) => transkrip_pengguna.push_str(&t),
            Ok(Kabar::TranskripAi(t, _)) => transkrip_ai.push_str(&t),
            Ok(Kabar::Terjemahan(t)) => println!("Terjemahan: {t}"),
            Ok(Kabar::Koreksi(daftar)) => {
                for k in daftar {
                    println!(">>> Koreksi: \"{}\" -> \"{}\" ({})", k.salah, k.benar, k.alasan);
                }
            }
            Ok(Kabar::Akhiri) => println!(">>> AI memanggil akhiri_obrolan"),
            Ok(Kabar::Disela) => println!("(disela)"),
            Ok(Kabar::Pemakaian { masuk, keluar }) => println!("Token giliran ini: masuk {masuk}, keluar {keluar}"),
            Ok(Kabar::GiliranSelesai(akhir)) => {
                println!("Suara giliran ini: {:.1} detik", akhir - akhir_lalu);
                akhir_lalu = akhir;
                match sisa_teks.next() {
                // Beberapa --teks: kirim berikutnya setelah AI selesai menjawab (untuk tes beberapa giliran).
                Some(t) if wav.is_none() => {
                    println!("Kirim teks: \"{t}\"");
                    transkrip_ai.push_str(" | ");
                    batas = Instant::now() + Duration::from_secs(60);
                    sesi.kirim_teks(&t);
                }
                _ if tunggu > 0 => {
                    if batas_tunggu.is_some() {
                        giliran_tambahan += 1;
                        println!(">>> giliran tambahan #{giliran_tambahan} (AI bicara tanpa diminta)");
                    } else {
                        println!("Giliran terakhir selesai, menunggu {tunggu} detik...");
                    }
                    batas_tunggu = Some(Instant::now() + Duration::from_secs(tunggu));
                    transkrip_ai.push_str(" | ");
                }
                _ => break,
                }
            }
            Ok(Kabar::Selesai(err)) => return Err(err.unwrap_or("Sesi ditutup sebelum menjawab".into())),
            Err(_) => {}
        }
    }
    while spk.antrean.sedang_bunyi(Duration::from_millis(300)) {
        std::thread::sleep(Duration::from_millis(100));
    }

    println!("\n--- Hasil ---");
    if wav.is_some() {
        println!("Transkrip pengguna: {}", transkrip_pengguna.trim());
    }
    println!("Transkrip AI      : {}", transkrip_ai.trim());
    if let Some(t) = audio_pertama {
        println!("Audio pertama terdengar {} ms setelah mulai", t.as_millis());
    } else {
        println!("PERINGATAN: tidak ada audio yang diterima");
    }
    drop(sesi);
    std::thread::sleep(Duration::from_millis(300));
    Ok(())
}

/// Kirim WAV per 100 ms secepat waktu nyata, lalu 1,5 detik hening supaya server tahu giliran selesai.
fn kirim_wav(sesi: &Sesi, path: &str) -> Result<(), String> {
    let wave = sherpa_onnx::Wave::read(path).ok_or_else(|| format!("Gagal membaca WAV: {path}"))?;
    if wave.sample_rate() != 16_000 {
        return Err(format!("WAV harus 16000 Hz, file ini {} Hz", wave.sample_rate()));
    }
    let pcm: Vec<i16> = wave.samples().iter().map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16).collect();
    println!("Kirim audio {:.1} detik dari {path} ...", pcm.len() as f32 / 16_000.0);
    for potong in pcm.chunks(1600).chain(std::iter::repeat_n(&[0i16; 1600][..], 15)) {
        sesi.kirim_audio(potong);
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}
