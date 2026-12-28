mod game;
pub mod gemini;
mod kunci;
pub mod mic;
pub mod pendengar;
pub mod sentencepiece;
mod simpanan;
pub mod speaker;
mod tray;
pub mod wakeword;

use pendengar::{Pendengar, Pengaturan, Status};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

// Command = fungsi Rust yang bisa dipanggil dari JavaScript lewat `invoke("nama", {...})`,
// mirip route + controller di Laravel. Nama argumen di JS memakai camelCase.

/// Mulai (atau mulai ulang) mendengarkan wake word dengan pengaturan dari tampilan.
/// `async` supaya berjalan di luar thread utama dan jendela tidak macet.
/// Kalau sedang dibisukan, pengaturan baru dipakai setelah mikrofon dinyalakan lagi.
#[tauri::command]
async fn mulai_mendengar(app: AppHandle, pendengar: State<'_, Pendengar>, pengaturan: Pengaturan) -> Result<(), String> {
    // Tanpa API key aplikasi tidak bisa dipakai, jadi mic pun tidak dibuka.
    if !kunci::status(&app).ada {
        return Err("API key Gemini belum diisi. Isi dulu di Pengaturan, bagian API key Gemini.".into());
    }
    pendengar.mulai(&app, pengaturan);
    Ok(())
}

#[tauri::command]
async fn atur_bisu(app: AppHandle, pendengar: State<'_, Pendengar>, bisu: bool) -> Result<(), String> {
    pendengar.atur_bisu(&app, bisu);
    Ok(())
}

/// Akhiri obrolan yang sedang berjalan dan kembali ke mode siaga.
#[tauri::command]
async fn akhiri_obrolan(pendengar: State<'_, Pendengar>) -> Result<(), String> {
    pendengar.akhiri_obrolan();
    Ok(())
}

/// Status terakhir, untuk tampilan yang baru dibuka (event sebelumnya mungkin terlewat).
#[tauri::command]
fn status_pendengar(pendengar: State<'_, Pendengar>) -> Status {
    pendengar.status()
}

#[tauri::command]
async fn daftar_mikrofon() -> Result<Vec<String>, String> {
    mic::list_input_devices()
}

/// Buka jendela pengaturan (atau tampilkan kalau sudah terbuka).
/// `async` wajib: di Windows membuat jendela dari command sinkron bisa membuat aplikasi macet.
#[tauri::command]
async fn buka_pengaturan(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("pengaturan") {
        let _ = w.unminimize();
        w.show().map_err(|e| e.to_string())?;
        return w.set_focus().map_err(|e| e.to_string());
    }
    WebviewWindowBuilder::new(&app, "pengaturan", WebviewUrl::App("index.html".into()))
        .title("Tutor Bahasa — Pengaturan")
        .inner_size(520.0, 760.0)
        .min_inner_size(420.0, 560.0)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Dipanggil tampilan setiap kali pemakaian token hari ini dihitung ulang.
#[tauri::command]
fn atur_kuota_habis(pendengar: State<'_, Pendengar>, habis: bool) {
    pendengar.atur_kuota_habis(habis);
}

/// Ada/tidaknya API key Gemini (isinya tidak pernah dikirim ke tampilan).
#[tauri::command]
fn status_api_key(app: AppHandle) -> kunci::StatusKunci {
    kunci::status(&app)
}

#[tauri::command]
fn simpan_api_key(app: AppHandle, kunci: String) -> Result<kunci::StatusKunci, String> {
    kunci::simpan(&app, &kunci)?;
    let st = kunci::status(&app);
    let _ = app.emit("api-key:berubah", st.clone());
    Ok(st)
}

#[tauri::command]
fn hapus_api_key(app: AppHandle, pendengar: State<'_, Pendengar>) -> Result<kunci::StatusKunci, String> {
    kunci::hapus(&app)?;
    let st = kunci::status(&app);
    if !st.ada {
        pendengar.berhenti(&app);
    }
    let _ = app.emit("api-key:berubah", st.clone());
    Ok(st)
}

/// Koreksi yang tersimpan, terbaru lebih dulu.
#[tauri::command]
async fn daftar_koreksi(app: AppHandle, batas: u32) -> Result<Vec<simpanan::KoreksiTersimpan>, String> {
    simpanan::daftar(&app, batas)
}

#[tauri::command]
async fn hapus_koreksi(app: AppHandle, id: i64) -> Result<(), String> {
    simpanan::hapus(&app, id)
}

#[tauri::command]
fn keluar(app: AppHandle) {
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Baca .env (dicari di folder kerja dan folder induknya) HANYA di build pengembangan (`tauri dev`).
    // Build release (`tauri build`, installer) tidak pernah membaca .env, walaupun .exe dijalankan dari folder proyek:
    // pemakai wajib mengisi API key sendiri lewat Pengaturan (lihat kunci.rs).
    #[cfg(debug_assertions)]
    let _ = dotenvy::dotenv();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(Pendengar::default())
        .setup(|app| {
            // Tanpa tray aplikasi tetap bisa dipakai lewat avatar, jadi kegagalannya tidak menghentikan aplikasi.
            if let Err(e) = tray::pasang(app.handle()) {
                eprintln!("[tray] gagal dipasang: {e}");
            }
            game::pantau(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            mulai_mendengar,
            atur_bisu,
            akhiri_obrolan,
            status_pendengar,
            daftar_mikrofon,
            buka_pengaturan,
            atur_kuota_habis,
            status_api_key,
            simpan_api_key,
            hapus_api_key,
            daftar_koreksi,
            hapus_koreksi,
            keluar
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
