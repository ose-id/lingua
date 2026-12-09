//! Tes langkah 2: tangkap mikrofon, deteksi wake word dengan sherpa-onnx, cetak log.
//!
//! Jalankan dari folder `src-tauri`:
//!   cargo run --example tes_wakeword -- --daftar                  daftar mikrofon
//!   cargo run --example tes_wakeword -- --rekam 5                 rekam 5 detik ke rekaman_16k.wav
//!   cargo run --example tes_wakeword                              deteksi "HEY TUTOR" dari mikrofon
//!   cargo run --example tes_wakeword -- --kata "OK BUDDY"         wake word lain (bahasa Inggris)
//!   cargo run --example tes_wakeword -- --detik 600               10 menit, lalu tampilkan ringkasan
//!   cargo run --example tes_wakeword -- --wav file.wav            deteksi dari file WAV (tanpa mic)
//!
//! Opsi lain: --mic <potongan nama>, --ambang <0..1> (default 0.25), --skor <angka> (default 1.0)
//! `--kata` boleh diulang untuk beberapa wake word sekaligus.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tutor_bahasa_lib::{mic, wakeword};

struct Opsi {
    daftar: bool,
    rekam: Option<u64>,
    detik: Option<u64>,
    wav: Option<PathBuf>,
    mic: Option<String>,
    kata: Vec<String>,
    ambang: f32,
    skor: f32,
}

fn baca_opsi() -> Result<Opsi, String> {
    let mut o = Opsi {
        daftar: false,
        rekam: None,
        detik: None,
        wav: None,
        mic: None,
        kata: Vec::new(),
        ambang: 0.25,
        skor: 1.0,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut nilai = || args.next().ok_or(format!("{a} butuh nilai"));
        match a.as_str() {
            "--daftar" => o.daftar = true,
            "--rekam" => o.rekam = Some(nilai()?.parse().map_err(|_| "--rekam butuh angka detik")?),
            "--detik" => o.detik = Some(nilai()?.parse().map_err(|_| "--detik butuh angka detik")?),
            "--wav" => o.wav = Some(PathBuf::from(nilai()?)),
            "--mic" => o.mic = Some(nilai()?),
            "--kata" => o.kata.push(nilai()?),
            "--ambang" => {
                o.ambang = nilai()?.parse().map_err(|_| "--ambang butuh angka 0..1")?;
                if !(0.0..=1.0).contains(&o.ambang) {
                    return Err("--ambang harus di antara 0 dan 1".into());
                }
            }
            "--skor" => o.skor = nilai()?.parse().map_err(|_| "--skor butuh angka")?,
            lain => return Err(format!("Opsi tidak dikenal: {lain}")),
        }
    }
    if o.kata.is_empty() {
        o.kata.push("HEY TUTOR".into());
    }
    Ok(o)
}

fn main() {
    if let Err(e) = jalankan() {
        eprintln!("\nGAGAL: {e}");
        std::process::exit(1);
    }
}

fn jalankan() -> Result<(), String> {
    let opsi = baca_opsi()?;
    let src_tauri = Path::new(env!("CARGO_MANIFEST_DIR"));

    if opsi.daftar {
        println!("Mikrofon yang tersedia:");
        for nama in mic::list_input_devices()? {
            println!("  - {nama}");
        }
        return Ok(());
    }

    if let Some(detik) = opsi.rekam {
        let (tx, rx) = mpsc::channel::<Vec<i16>>();
        let m = mic::start(opsi.mic.as_deref(), tx)?;
        cetak_mic(&m);
        return rekam(&rx, detik, &src_tauri.join("rekaman_16k.wav"));
    }

    let t = Instant::now();
    let mut ww = wakeword::WakeWord::new(&wakeword::Config {
        model_dir: src_tauri.join("resources/kws"),
        keywords: opsi.kata.clone(),
        threshold: opsi.ambang,
        score: opsi.skor,
        num_threads: 1,
    })?;
    println!("Model siap dalam {} ms (ambang {}, skor {})", t.elapsed().as_millis(), opsi.ambang, opsi.skor);
    for k in &ww.keywords {
        println!("  wake word \"{}\" -> token: {}", k.text, k.tokens.join(" "));
    }

    if let Some(wav) = &opsi.wav {
        return dari_wav(&mut ww, wav);
    }

    let (tx, rx) = mpsc::channel::<Vec<i16>>();
    let m = mic::start(opsi.mic.as_deref(), tx)?;
    cetak_mic(&m);
    println!("Ucapkan wake word-nya. Tekan Ctrl+C untuk berhenti.\n");

    let mulai = Instant::now();
    let batas = opsi.detik.map(Duration::from_secs);
    let mut deteksi = 0u32;
    let mut audio_detik = 0f64;
    let mut proses = Duration::ZERO;
    let mut level_buf: Vec<i16> = Vec::new();
    let mut level_terakhir = Instant::now();

    loop {
        if batas.is_some_and(|b| mulai.elapsed() >= b) {
            break;
        }
        let chunk = match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(c) => c,
            Err(mpsc::RecvTimeoutError::Timeout) => return Err("Tidak ada audio dari mikrofon selama 2 detik".into()),
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err("Stream mikrofon berhenti".into()),
        };
        level_buf.extend_from_slice(&chunk);
        audio_detik += chunk.len() as f64 / mic::TARGET_RATE as f64;

        let t = Instant::now();
        let hasil = ww.process(&chunk);
        proses += t.elapsed();
        if let Some(kata) = hasil {
            deteksi += 1;
            println!("\r[{}] WAKE WORD terdeteksi: \"{kata}\" (ke-{deteksi})                    ", waktu(mulai));
        }

        // Meteran suara tiap detik, berguna untuk melihat seberapa keras suara game.
        if level_terakhir.elapsed() >= Duration::from_secs(1) {
            let db = mic::level_dbfs(&level_buf);
            let bar = "#".repeat(((db + 60.0).max(0.0) / 2.0) as usize);
            print!("\r[{}] level {:6.1} dBFS {:<30}", waktu(mulai), db, bar);
            let _ = std::io::stdout().flush();
            level_buf.clear();
            level_terakhir = Instant::now();
        }
    }

    let menit = mulai.elapsed().as_secs_f32() / 60.0;
    println!("\n\nRingkasan: {deteksi} deteksi dalam {menit:.1} menit.");
    // RTF (real-time factor): waktu proses / durasi audio. Di bawah 1 berarti sanggup real-time.
    println!("Beban CPU: RTF {:.3} (1 detik audio diproses dalam {:.0} ms)", rtf(proses, audio_detik), rtf(proses, audio_detik) * 1000.0);
    Ok(())
}

fn rtf(proses: Duration, audio_detik: f64) -> f64 {
    if audio_detik > 0.0 { proses.as_secs_f64() / audio_detik } else { 0.0 }
}

fn cetak_mic(m: &mic::Mic) {
    println!(
        "Mikrofon: {} ({} Hz, {} kanal) -> diubah ke {} Hz mono",
        m.device_name, m.input_rate, m.channels, mic::TARGET_RATE
    );
}

/// Deteksi dari file WAV, dipotong 100 ms seperti aliran mic.
fn dari_wav(ww: &mut wakeword::WakeWord, path: &Path) -> Result<(), String> {
    let p = path.to_str().ok_or("Path WAV bukan UTF-8")?;
    let wave = sherpa_onnx::Wave::read(p).ok_or_else(|| format!("Gagal membaca WAV: {p}"))?;
    if wave.sample_rate() as u32 != wakeword::SAMPLE_RATE {
        return Err(format!("WAV harus 16000 Hz, file ini {} Hz", wave.sample_rate()));
    }
    let mut samples = wave.samples().to_vec();
    samples.extend(std::iter::repeat_n(0.0, wakeword::SAMPLE_RATE as usize / 2)); // jeda di akhir
    let durasi = samples.len() as f64 / wakeword::SAMPLE_RATE as f64;
    println!("File: {} ({durasi:.1} detik)", path.display());

    let t = Instant::now();
    let mut deteksi = 0;
    for (i, chunk) in samples.chunks(wakeword::SAMPLE_RATE as usize / 10).enumerate() {
        if let Some(kata) = ww.process_f32(chunk) {
            deteksi += 1;
            println!("  [{:.1} s] terdeteksi: \"{kata}\"", (i + 1) as f64 / 10.0);
        }
    }
    println!("{deteksi} deteksi. RTF {:.3}", rtf(t.elapsed(), durasi));
    Ok(())
}

fn waktu(mulai: Instant) -> String {
    let s = mulai.elapsed().as_secs();
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// Rekam audio hasil konversi ke WAV, untuk didengar ulang dan memastikan suara jernih.
fn rekam(rx: &mpsc::Receiver<Vec<i16>>, detik: u64, path: &Path) -> Result<(), String> {
    print!("\nTekan Enter untuk mulai merekam {detik} detik...");
    let _ = std::io::stdout().flush();
    let _ = std::io::stdin().read_line(&mut String::new());
    while rx.try_recv().is_ok() {} // buang audio yang masuk selama menunggu Enter
    println!(">>> MEREKAM {detik} detik, bicaralah sekarang...");
    let target = (mic::TARGET_RATE as u64 * detik) as usize;
    let mut pcm: Vec<i16> = Vec::with_capacity(target);
    while pcm.len() < target {
        let chunk = rx.recv_timeout(Duration::from_secs(2)).map_err(|_| "Tidak ada audio dari mikrofon")?;
        pcm.extend_from_slice(&chunk);
    }
    pcm.truncate(target);
    tulis_wav(path, &pcm, mic::TARGET_RATE).map_err(|e| e.to_string())?;
    println!("Tersimpan: {} (level rata-rata {:.1} dBFS)", path.display(), mic::level_dbfs(&pcm));
    println!("Cek deteksinya: cargo run --example tes_wakeword -- --wav rekaman_16k.wav");
    Ok(())
}

fn tulis_wav(path: &Path, pcm: &[i16], rate: u32) -> std::io::Result<()> {
    let data_len = (pcm.len() * 2) as u32;
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data_len).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?; // ukuran blok fmt
    f.write_all(&1u16.to_le_bytes())?; // PCM
    f.write_all(&1u16.to_le_bytes())?; // mono
    f.write_all(&rate.to_le_bytes())?;
    f.write_all(&(rate * 2).to_le_bytes())?; // byte per detik
    f.write_all(&2u16.to_le_bytes())?; // byte per sampel
    f.write_all(&16u16.to_le_bytes())?; // bit per sampel
    f.write_all(b"data")?;
    f.write_all(&data_len.to_le_bytes())?;
    for s in pcm {
        f.write_all(&s.to_le_bytes())?;
    }
    f.flush()
}
