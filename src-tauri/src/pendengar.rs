//! "Pendengar": thread latar belakang yang memegang mikrofon dan detektor kata kunci,
//! lalu mengabari tampilan (Vue) lewat event Tauri.
//!
//! Ada dua mode:
//! - **siaga**: menunggu wake word. Audio tidak dikirim ke mana pun.
//! - **obrolan**: setelah wake word. Berakhir bila pengguna mengucapkan kata stop,
//!   diam selama `diam_detik`, atau menekan tombol "Akhiri" di tampilan.
//!   Di mode ini audio mic dialirkan ke Gemini Live dan jawabannya diputar ke speaker.
//!
//! Satu model sherpa-onnx dipakai untuk wake word dan kata stop sekaligus. Hasil deteksi
//! disaring sesuai mode: di siaga hanya wake word yang dihitung, di obrolan hanya kata stop.
//!
//! Event yang dikirim ke tampilan:
//! - `wakeword:status`  — perubahan keadaan dan mode
//! - `wakeword:level`   — tingkat suara mic, 10 kali per detik
//! - `wakeword:deteksi` — wake word terdeteksi (obrolan dimulai)
//! - `obrolan:selesai`  — obrolan berakhir, beserta alasannya
//! - `gemini:status`, `gemini:transkrip`, `gemini:giliran-selesai`, `gemini:disela`, `gemini:terjemahan`,
//!   `gemini:koreksi` — sesi Gemini
//!
//! Catatan Rust: mikrofon (`cpal::Stream`) tidak boleh pindah thread, jadi mic dan detektor
//! dibuat di dalam thread pendengar itu sendiri. Thread utama hanya menyimpan "tombol"
//! (`AtomicBool`) untuk berhenti dan mengakhiri obrolan.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Emitter, Manager};

use crate::gemini::{self, Kabar, KonfigSesi, Sesi};
use crate::{mic, speaker, wakeword};

/// Selisih (dB) di atas derau latar yang dianggap suara orang bicara.
const MARGIN_SUARA_DB: f32 = 10.0;
/// Setelah antrean suara AI habis, sisa di buffer perangkat dan gema ruangan masih terdengar sebentar.
const EKOR_SUARA_AI: Duration = Duration::from_millis(400);
/// Bunyi naik saat obrolan dimulai, turun saat selesai (Hz).
const DING: [f32; 2] = [880.0, 1320.0];
const DONG: [f32; 2] = [1320.0, 660.0];

/// Pengaturan dari tampilan. Untuk sementara disimpan di localStorage tampilan;
/// nanti dipindah ke file pengaturan.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Pengaturan {
    /// Wake word dalam teks biasa (bahasa Inggris, huruf A–Z).
    pub kata: Vec<String>,
    /// Kata untuk mengakhiri obrolan.
    pub kata_stop: Vec<String>,
    /// Obrolan berakhir otomatis setelah diam sekian detik.
    pub diam_detik: u32,
    /// Ambang deteksi 0..1. Makin tinggi, makin jarang salah deteksi.
    pub ambang: f32,
    /// Bonus skor token kata kunci. Makin tinggi, makin mudah terdeteksi.
    pub skor: f32,
    /// Nama mikrofon. Kosong/None = mikrofon default Windows.
    pub mic: Option<String>,
    /// Model Gemini Live (tanpa awalan `models/`).
    pub model: String,
    /// Suara AI (nama suara bawaan Gemini).
    pub suara: String,
    /// Bahasa yang dilatih, dalam bahasa Inggris (misalnya "English").
    pub bahasa: String,
    /// Level CEFR (A1–C2).
    pub level: String,
    /// "speaker" | "headphone" | lainnya = otomatis (dari jenis perangkat menurut Windows).
    /// Speaker: mic ditahan selama AI bicara supaya AI tidak mendengar suaranya sendiri; akibatnya AI tidak bisa dipotong.
    pub keluaran: String,
    /// Tampilkan terjemahan ucapan AI.
    pub terjemahan: bool,
    /// Bahasa terjemahan, dalam bahasa Inggris (misalnya "Indonesian").
    pub bahasa_terjemahan: String,
    /// Tampilkan dan catat koreksi untuk kesalahan pengguna.
    pub koreksi: bool,
    /// Berhenti mendengarkan selama ada game (aplikasi layar penuh).
    pub mode_game: bool,
}

impl Default for Pengaturan {
    fn default() -> Self {
        Self {
            kata: vec!["HELLO FRIEND".into()],
            kata_stop: vec!["STOP".into()],
            diam_detik: 15,
            ambang: 0.25,
            skor: 1.0,
            mic: None,
            model: "gemini-4-live".into(),
            suara: "Kore".into(),
            bahasa: "English".into(),
            level: "B1".into(),
            keluaran: "otomatis".into(),
            terjemahan: true,
            bahasa_terjemahan: "Indonesian".into(),
            koreksi: true,
            mode_game: true,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct KataInfo {
    pub teks: String,
    pub token: String,
    /// "wake" atau "stop"
    pub jenis: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    /// "berhenti" | "memuat" | "mendengarkan" | "bisu" (dibisukan pengguna) | "game" (dijeda, ada layar penuh) | "error"
    pub keadaan: String,
    /// "siaga" | "obrolan" (hanya bermakna saat keadaan = "mendengarkan")
    pub mode: String,
    pub pesan: String,
    pub mic: String,
    /// "speaker" | "headphone": hasil akhir pengaturan `keluaran`. Kosong kalau tidak mendengarkan.
    pub keluaran: String,
    pub kata: Vec<KataInfo>,
    pub diam_detik: u32,
}

impl Default for Status {
    fn default() -> Self {
        Self {
            keadaan: "berhenti".into(),
            mode: "siaga".into(),
            pesan: String::new(),
            mic: String::new(),
            keluaran: String::new(),
            kata: Vec::new(),
            diam_detik: 0,
        }
    }
}

#[derive(Clone, Serialize)]
struct Level {
    db: f32,
    /// Perkiraan derau latar (dBFS). Suara di atas `lantai + 10 dB` dianggap bicara.
    lantai: f32,
    /// Detik sejak terakhir terdengar suara bicara (hanya dihitung di mode obrolan).
    diam: f32,
    /// AI sedang bersuara.
    ai: bool,
    /// Posisi audio AI yang sedang diputar (detik), untuk menyorot kata yang sedang diucapkan.
    posisi_ai: f64,
    /// Jumlah error stream mic (overrun) sejak mulai mendengarkan.
    overrun: u32,
}

#[derive(Clone, Serialize)]
struct Deteksi {
    kata: String,
    /// Waktu, milidetik sejak 1970 (dipakai `new Date(...)` di JavaScript).
    waktu: u64,
}

#[derive(Clone, Serialize)]
struct Selesai {
    /// "stop" | "ai" (AI memahami permintaan berhenti) | "diam" | "manual" | "error" | "kuota"
    alasan: String,
    /// Kata stop yang diucapkan (kalau alasannya "stop").
    kata: String,
    /// Pesan error (kalau alasannya "error").
    pesan: String,
    waktu: u64,
    durasi_detik: f32,
}

#[derive(Clone, Serialize)]
struct SesiStatus {
    /// "menyambung" | "tersambung"
    keadaan: String,
    pesan: String,
}

#[derive(Clone, Serialize)]
struct Transkrip {
    /// "pengguna" | "ai"
    peran: String,
    /// Potongan teks (disambung di tampilan).
    teks: String,
    /// Untuk AI: posisi audio (detik) tempat potongan ini mulai diucapkan.
    mulai: Option<f64>,
}

#[derive(Clone, Serialize)]
struct GiliranSelesai {
    /// Posisi audio (detik) di akhir jawaban AI.
    akhir: f64,
}

#[derive(Clone, Serialize)]
struct Terjemahan {
    teks: String,
}

/// Token yang dipakai satu giliran (bukan akumulasi; tampilan yang menjumlahkan).
#[derive(Clone, Serialize)]
struct Pemakaian {
    masuk: u64,
    keluar: u64,
}

/// Disimpan sebagai state Tauri (`app.manage(...)`), mirip singleton di service container Laravel.
#[derive(Default)]
pub struct Pendengar {
    worker: Mutex<Worker>,
    status: Mutex<Status>,
    /// Diisi tampilan: true kalau batas token harian sudah tercapai. Wake word lalu tidak membuka sesi Gemini.
    kuota_habis: AtomicBool,
    /// Pengaturan terakhir dari tampilan. None = belum pernah dimulai, atau dihentikan (API key dihapus).
    pengaturan: Mutex<Option<Pengaturan>>,
    /// Dibisukan pengguna (menu tray atau avatar).
    bisu: AtomicBool,
    /// Ada aplikasi layar penuh (diisi `game::pantau`).
    game: AtomicBool,
}

#[derive(Default)]
struct Worker {
    stop: Option<Arc<AtomicBool>>,
    akhiri: Option<Arc<AtomicBool>>,
    handle: Option<JoinHandle<()>>,
}

impl Pendengar {
    /// Mulai (atau mulai ulang dengan pengaturan baru). Kalau sedang dibisukan atau dijeda, pengaturannya disimpan
    /// dan dipakai nanti.
    pub fn mulai(&self, app: &AppHandle, pengaturan: Pengaturan) {
        *self.pengaturan.lock().unwrap() = Some(pengaturan);
        self.mulai_ulang(app);
    }

    /// Berhenti sampai `mulai` dipanggil lagi.
    pub fn berhenti(&self, app: &AppHandle) {
        *self.pengaturan.lock().unwrap() = None;
        self.mulai_ulang(app);
    }

    pub fn bisu(&self) -> bool {
        self.bisu.load(Ordering::Relaxed)
    }

    /// Bisukan / nyalakan lagi. Saat bisu mikrofon benar-benar dilepas, bukan hanya diabaikan.
    pub fn atur_bisu(&self, app: &AppHandle, bisu: bool) {
        if self.bisu.swap(bisu, Ordering::Relaxed) != bisu {
            self.mulai_ulang(app);
        }
    }

    /// Dipanggil berkala oleh `game::pantau`.
    pub fn atur_game(&self, app: &AppHandle, ada: bool) {
        // Obrolan yang sedang berjalan tidak diputus; dijeda setelah selesai.
        if ada && self.status.lock().unwrap().mode == "obrolan" {
            return;
        }
        if self.game.swap(ada, Ordering::Relaxed) == ada {
            return;
        }
        // Mulai ulang hanya kalau memang berpengaruh.
        let dipakai = self.pengaturan.lock().unwrap().as_ref().is_some_and(|p| p.mode_game);
        if dipakai && !self.bisu() {
            self.mulai_ulang(app);
        }
    }

    /// Alasan pendengar tidak boleh membuka mikrofon sekarang.
    fn tahanan(&self, p: &Pengaturan) -> Option<&'static str> {
        if self.bisu() {
            Some("bisu")
        } else if p.mode_game && self.game.load(Ordering::Relaxed) {
            Some("game")
        } else {
            None
        }
    }

    /// Hentikan pendengar yang berjalan, lalu masuk ke keadaan yang sesuai dengan pengaturan, bisu, dan mode game.
    /// Tidak memblokir: semuanya terjadi di thread baru.
    fn mulai_ulang(&self, app: &AppHandle) {
        let app = app.clone();
        let mut w = self.worker.lock().unwrap();
        if let Some(stop) = w.stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        let lama = w.handle.take();
        let stop = Arc::new(AtomicBool::new(false));
        let akhiri = Arc::new(AtomicBool::new(false));
        let (stop_t, akhiri_t) = (stop.clone(), akhiri.clone());
        let handle = std::thread::spawn(move || {
            // Tunggu pendengar lama benar-benar selesai supaya tidak ada dua mic sekaligus.
            if let Some(h) = lama {
                let _ = h.join();
            }
            if stop_t.load(Ordering::Relaxed) {
                return; // sudah ada permintaan yang lebih baru
            }
            let pendengar = app.state::<Pendengar>();
            let pengaturan = pendengar.pengaturan.lock().unwrap().clone();
            match pengaturan {
                None => set_status(&app, &status("berhenti", "")),
                Some(p) => match pendengar.tahanan(&p) {
                    Some(alasan) => set_status(&app, &status(alasan, "")),
                    None => jalankan(&app, &p, &stop_t, &akhiri_t),
                },
            }
        });
        w.stop = Some(stop);
        w.akhiri = Some(akhiri);
        w.handle = Some(handle);
    }

    /// Akhiri obrolan yang sedang berjalan (kembali ke siaga).
    pub fn akhiri_obrolan(&self) {
        if let Some(akhiri) = &self.worker.lock().unwrap().akhiri {
            akhiri.store(true, Ordering::Relaxed);
        }
    }

    pub fn atur_kuota_habis(&self, habis: bool) {
        self.kuota_habis.store(habis, Ordering::Relaxed);
    }

    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }
}

fn set_status(app: &AppHandle, status: &Status) {
    println!("[pendengar] {} {} {}", status.keadaan, status.mode, status.pesan);
    *app.state::<Pendengar>().status.lock().unwrap() = status.clone();
    let _ = app.emit("wakeword:status", status.clone());
    crate::tray::perbarui(app, status);
}

fn status(keadaan: &str, pesan: impl Into<String>) -> Status {
    Status { keadaan: keadaan.into(), pesan: pesan.into(), ..Default::default() }
}

fn sekarang_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Rapikan daftar kata: buang spasi berlebih dan baris kosong, jadikan huruf besar.
fn rapikan(kata: &[String]) -> Vec<String> {
    kata.iter()
        .map(|k| k.split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase())
        .filter(|k| !k.is_empty())
        .collect()
}

fn jalankan(app: &AppHandle, pengaturan: &Pengaturan, stop: &AtomicBool, akhiri: &AtomicBool) {
    // Ok = diminta berhenti; thread penggantinya (`mulai_ulang`) yang mengatur status berikutnya.
    if let Err(e) = dengarkan(app, pengaturan, stop, akhiri) {
        set_status(app, &status("error", e));
    }
}

fn dengarkan(app: &AppHandle, pengaturan: &Pengaturan, stop: &AtomicBool, akhiri: &AtomicBool) -> Result<(), String> {
    set_status(app, &status("memuat", "Memuat model wake word..."));
    let model_dir = cari_model(app)?;

    let wake = rapikan(&pengaturan.kata);
    if wake.is_empty() {
        return Err("Isi minimal satu wake word".into());
    }
    // Kata yang sudah jadi wake word tidak boleh sekaligus jadi kata stop.
    let kata_stop: Vec<String> = rapikan(&pengaturan.kata_stop).into_iter().filter(|k| !wake.contains(k)).collect();
    let set_wake: HashSet<String> = wake.iter().cloned().collect();
    let set_stop: HashSet<String> = kata_stop.iter().cloned().collect();
    let diam_maks = Duration::from_secs(pengaturan.diam_detik.max(3) as u64);

    let mut ww = wakeword::WakeWord::new(&wakeword::Config {
        model_dir: model_dir.clone(),
        keywords: wake.iter().chain(&kata_stop).cloned().collect(),
        threshold: pengaturan.ambang,
        score: pengaturan.skor,
        num_threads: 1,
    })?;
    if stop.load(Ordering::Relaxed) {
        return Ok(());
    }

    let (tx, rx) = mpsc::channel::<Vec<i16>>();
    let m = mic::start(pengaturan.mic.as_deref().map(str::trim).filter(|m| !m.is_empty()), tx)?;
    let spk = speaker::start()?;
    let antrean = spk.antrean.clone();
    let pakai_speaker = match pengaturan.keluaran.as_str() {
        "speaker" => true,
        "headphone" => false,
        _ => !spk.di_telinga,
    };
    println!("[pendengar] keluaran: {} -> {}", spk.device_name, if pakai_speaker { "speaker, mic ditahan saat AI bicara" } else { "headphone" });

    let mut st = Status {
        keadaan: "mendengarkan".into(),
        mode: "siaga".into(),
        pesan: format!("Model: {}", model_dir.display()),
        mic: format!("{} ({} Hz, {} kanal)", m.device_name, m.input_rate, m.channels),
        keluaran: if pakai_speaker { "speaker" } else { "headphone" }.into(),
        kata: ww
            .keywords
            .iter()
            .map(|k| KataInfo {
                teks: k.text.clone(),
                token: k.tokens.join(" "),
                jenis: if set_stop.contains(&k.text) { "stop" } else { "wake" }.into(),
            })
            .collect(),
        diam_detik: diam_maks.as_secs() as u32,
    };
    set_status(app, &st);

    let terjemahan = pengaturan.terjemahan.then(|| pengaturan.bahasa_terjemahan.trim().to_string()).filter(|t| !t.is_empty());
    // Penjelasan koreksi memakai bahasa terjemahan (bahasa yang dipahami pengguna), walaupun terjemahannya sendiri dimatikan.
    let koreksi = pengaturan.koreksi.then(|| match pengaturan.bahasa_terjemahan.trim() {
        "" => "Indonesian".to_string(),
        b => b.to_string(),
    });
    let mut obrolan_mulai: Option<Instant> = None;
    let mut sesi_ms: u64 = 0; // waktu mulai obrolan, dicatat bersama koreksi
    // AI memanggil `akhiri_obrolan`: tunggu sampai pamitannya selesai diucapkan, baru obrolan ditutup.
    let mut akhiri_ai: Option<Instant> = None;
    let mut akhiri_ai_giliran_selesai = false;
    let mut sesi: Option<Sesi> = None;
    let mut terakhir_bicara = Instant::now();
    let mut lantai: Option<f32> = None;
    let mut level_buf: Vec<i16> = Vec::with_capacity(2048);
    let mut audio_terakhir = Instant::now();

    // Kembali ke siaga: tutup sesi Gemini, hentikan suara AI, kabari tampilan.
    let selesai = |st: &mut Status, sesi: &mut Option<Sesi>, mulai: Instant, alasan: &str, kata: String, pesan: String| {
        println!("[pendengar] obrolan selesai: {alasan} {kata} {pesan}");
        *sesi = None; // drop = WebSocket ditutup
        antrean.kosongkan();
        antrean.nada(&DONG);
        let _ = app.emit(
            "obrolan:selesai",
            Selesai {
                alasan: alasan.into(),
                kata,
                pesan,
                waktu: sekarang_ms(),
                durasi_detik: mulai.elapsed().as_secs_f32(),
            },
        );
        st.mode = "siaga".into();
        set_status(app, st);
    };

    while !stop.load(Ordering::Relaxed) {
        let chunk = match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(c) => c,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if audio_terakhir.elapsed() > Duration::from_secs(3) {
                    return Err("Tidak ada audio dari mikrofon selama 3 detik. Mic dicabut atau dipakai aplikasi lain?".into());
                }
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err("Stream mikrofon berhenti".into()),
        };
        audio_terakhir = Instant::now();

        // Mode speaker: selama AI bersuara (plus sedikit ekor), mic dianggap hanya menangkap suara AI.
        let ai_bunyi = antrean.sedang_bunyi(EKOR_SUARA_AI);
        let mic_ditahan = pakai_speaker && ai_bunyi;

        if let Some(kata) = ww.process(&chunk) {
            match obrolan_mulai {
                None if set_wake.contains(&kata) && app.state::<Pendengar>().kuota_habis.load(Ordering::Relaxed) => {
                    println!("[pendengar] wake word {kata}, tapi batas token harian sudah tercapai");
                    antrean.nada(&DONG);
                    let _ = app.emit(
                        "obrolan:selesai",
                        Selesai {
                            alasan: "kuota".into(),
                            kata,
                            pesan: "Batas token harian tercapai. Ubah batasnya di Pengaturan.".into(),
                            waktu: sekarang_ms(),
                            durasi_detik: 0.0,
                        },
                    );
                }
                None if set_wake.contains(&kata) => {
                    println!("[pendengar] wake word: {kata}");
                    let _ = app.emit("wakeword:deteksi", Deteksi { kata, waktu: sekarang_ms() });
                    obrolan_mulai = Some(Instant::now());
                    sesi_ms = sekarang_ms();
                    akhiri_ai = None;
                    terakhir_bicara = Instant::now();
                    akhiri.store(false, Ordering::Relaxed);
                    antrean.nada(&DING);
                    // Baru sekarang audio boleh dikirim ke cloud.
                    let _ = app.emit("gemini:status", SesiStatus { keadaan: "menyambung".into(), pesan: String::new() });
                    sesi = Some(Sesi::buka(
                        KonfigSesi {
                            api_key: crate::kunci::baca(app),
                            model: pengaturan.model.trim().to_string(),
                            suara: pengaturan.suara.trim().to_string(),
                            instruksi: gemini::instruksi_tutor(pengaturan.bahasa.trim(), pengaturan.level.trim(), terjemahan.as_deref(), koreksi.as_deref()),
                            terjemahan: terjemahan.clone(),
                            koreksi: koreksi.clone(),
                            verbose: false,
                        },
                        antrean.clone(),
                    ));
                    st.mode = "obrolan".into();
                    set_status(app, &st);
                }
                Some(mulai) if set_stop.contains(&kata) && !mic_ditahan => {
                    selesai(&mut st, &mut sesi, mulai, "stop", kata, String::new());
                    obrolan_mulai = None;
                }
                _ => {} // kata kunci yang tidak berlaku di mode ini diabaikan
            }
        }

        // Alirkan audio ke Gemini (diganti hening kalau mic sedang ditahan).
        if let Some(s) = &sesi {
            if mic_ditahan {
                s.kirim_audio(&vec![0; chunk.len()]);
            } else {
                s.kirim_audio(&chunk);
            }
        }

        // Kabar dari sesi Gemini.
        let mut sesi_selesai: Option<Option<String>> = None;
        if let Some(s) = &sesi {
            while let Ok(k) = s.kabar.try_recv() {
                terakhir_bicara = Instant::now(); // ada kegiatan, jangan dianggap diam
                match k {
                    Kabar::Tersambung => {
                        println!("[gemini] sesi tersambung");
                        let _ = app.emit("gemini:status", SesiStatus { keadaan: "tersambung".into(), pesan: String::new() });
                    }
                    Kabar::TranskripPengguna(t) => {
                        let _ = app.emit("gemini:transkrip", Transkrip { peran: "pengguna".into(), teks: t, mulai: None });
                    }
                    Kabar::TranskripAi(t, mulai) => {
                        let _ = app.emit("gemini:transkrip", Transkrip { peran: "ai".into(), teks: t, mulai: Some(mulai) });
                    }
                    Kabar::Terjemahan(teks) => {
                        let _ = app.emit("gemini:terjemahan", Terjemahan { teks });
                    }
                    Kabar::Koreksi(daftar) => {
                        let tersimpan =
                            crate::simpanan::simpan(app, sekarang_ms(), sesi_ms, pengaturan.bahasa.trim(), pengaturan.level.trim(), daftar);
                        let _ = app.emit("gemini:koreksi", tersimpan);
                    }
                    Kabar::Pemakaian { masuk, keluar } => {
                        let _ = app.emit("gemini:pemakaian", Pemakaian { masuk, keluar });
                    }
                    Kabar::Akhiri => {
                        println!("[gemini] AI mengakhiri obrolan atas permintaan pengguna");
                        akhiri_ai = Some(Instant::now());
                        akhiri_ai_giliran_selesai = false;
                    }
                    Kabar::GiliranSelesai(akhir) => {
                        if akhiri_ai.is_some() {
                            akhiri_ai_giliran_selesai = true;
                        }
                        let _ = app.emit("gemini:giliran-selesai", GiliranSelesai { akhir });
                    }
                    Kabar::Disela => {
                        println!("[gemini] ucapan AI dihentikan: Gemini mendengar suara dari mikrofon");
                        let _ = app.emit("gemini:disela", ());
                    }
                    Kabar::Selesai(err) => {
                        println!("[gemini] sesi berakhir: {}", err.as_deref().unwrap_or("ditutup"));
                        sesi_selesai = Some(err);
                    }
                }
            }
        }
        if let (Some(err), Some(mulai)) = (sesi_selesai, obrolan_mulai) {
            let pesan = err.unwrap_or_else(|| "Sesi Gemini ditutup".into());
            selesai(&mut st, &mut sesi, mulai, "error", String::new(), pesan);
            obrolan_mulai = None;
        }

        // Permintaan berhenti yang dipahami AI: tutup setelah giliran pamitan selesai dan suaranya habis diputar
        // (paling lama 10 detik, kalau giliran selesai tidak pernah datang).
        if let (Some(t), Some(mulai)) = (akhiri_ai, obrolan_mulai) {
            if (akhiri_ai_giliran_selesai && !antrean.sedang_bunyi(EKOR_SUARA_AI)) || t.elapsed() > Duration::from_secs(10) {
                akhiri_ai = None;
                selesai(&mut st, &mut sesi, mulai, "ai", String::new(), String::new());
                obrolan_mulai = None;
            }
        }

        // Tombol "Akhiri" di tampilan.
        if akhiri.swap(false, Ordering::Relaxed) {
            if let Some(mulai) = obrolan_mulai.take() {
                selesai(&mut st, &mut sesi, mulai, "manual", String::new(), String::new());
            }
        }

        // Tiap 100 ms audio: hitung level, perbarui perkiraan derau, cek diam, kirim ke tampilan.
        level_buf.extend_from_slice(&chunk);
        if level_buf.len() >= (mic::TARGET_RATE / 10) as usize {
            let db = mic::level_dbfs(&level_buf);
            level_buf.clear();
            // Lantai derau: langsung turun mengikuti suara terpelan, naik pelan-pelan (±0,2 dB/detik),
            // supaya bicara panjang tidak ikut dianggap derau.
            let l = lantai.map_or(db, |l| if db < l { db } else { l + 0.02 });
            lantai = Some(l);
            // Pengguna bicara, atau AI sedang bersuara: keduanya bukan "diam".
            if (db > l + MARGIN_SUARA_DB && !mic_ditahan) || ai_bunyi {
                terakhir_bicara = Instant::now();
            }
            let diam = if obrolan_mulai.is_some() { terakhir_bicara.elapsed().as_secs_f32() } else { 0.0 };
            let _ = app.emit(
                "wakeword:level",
                Level {
                    db,
                    lantai: l,
                    diam,
                    ai: ai_bunyi,
                    posisi_ai: antrean.posisi_putar(),
                    overrun: m.errors.load(Ordering::Relaxed),
                },
            );
            if let Some(mulai) = obrolan_mulai {
                if terakhir_bicara.elapsed() >= diam_maks {
                    selesai(&mut st, &mut sesi, mulai, "diam", String::new(), String::new());
                    obrolan_mulai = None;
                }
            }
        }
    }
    // Dihentikan di tengah obrolan (dibisukan, atau pengaturan diganti): kabari tampilan bahwa obrolannya selesai.
    if let Some(mulai) = obrolan_mulai {
        selesai(&mut st, &mut sesi, mulai, "manual", String::new(), String::new());
    }
    Ok(())
}

/// Folder model: di installer ada di folder resource aplikasi. Saat `tauri dev`, Tauri menyalin
/// resource ke `target/debug`; kalau belum tersalin, pakai folder sumber `src-tauri/resources/kws`.
fn cari_model(app: &AppHandle) -> Result<PathBuf, String> {
    let ada = |p: &PathBuf| p.join(wakeword::ENCODER).is_file();
    let resource = app
        .path()
        .resolve("resources/kws", BaseDirectory::Resource)
        .map_err(|e| format!("Folder resource tidak bisa ditentukan: {e}"))?;
    if ada(&resource) {
        return Ok(resource);
    }
    #[cfg(debug_assertions)]
    {
        let sumber = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/kws");
        if ada(&sumber) {
            return Ok(sumber);
        }
    }
    Err(format!(
        "File model wake word tidak ditemukan di {}. Lihat src-tauri/resources/kws/README.md",
        resource.display()
    ))
}
