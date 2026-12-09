//! API key Gemini milik pemakai.
//!
//! Diisi lewat jendela Pengaturan dan disimpan di `%APPDATA%\com.tutorbahasa.desktop\gemini_api_key`
//! (folder milik akun Windows pemakai). Kalau file itu tidak ada, di build pengembangan (`npm run tauri dev`)
//! dipakai `GEMINI_API_KEY` dari `.env`. Build release (installer) tidak pernah memakai `.env` atau variabel
//! lingkungan: tanpa kunci di Pengaturan, aplikasi tidak mau mendengarkan.
//!
//! Kunci tidak pernah dikirim kembali ke tampilan, dicetak, atau di-emit: tampilan hanya tahu ada/tidaknya.

use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Manager};

const NAMA_FILE: &str = "gemini_api_key";

/// Yang boleh diketahui tampilan tentang kunci.
#[derive(Clone, Serialize)]
pub struct StatusKunci {
    pub ada: bool,
    /// "pengaturan" (disimpan lewat aplikasi) | "env" (dari .env) | "" (belum ada)
    pub sumber: String,
}

fn lokasi(app: &AppHandle) -> Result<PathBuf, String> {
    let folder = app.path().app_config_dir().map_err(|e| format!("Folder data aplikasi tidak ditemukan: {e}"))?;
    Ok(folder.join(NAMA_FILE))
}

fn dari_file(app: &AppHandle) -> Option<String> {
    let isi = fs::read_to_string(lokasi(app).ok()?).ok()?;
    let k = isi.trim();
    (!k.is_empty()).then(|| k.to_string())
}

fn dari_env() -> Option<String> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var("GEMINI_API_KEY").ok().map(|k| k.trim().to_string()).filter(|k| !k.is_empty())
}

/// Kunci yang dipakai untuk sesi Gemini (kosong kalau belum diisi).
pub fn baca(app: &AppHandle) -> String {
    dari_file(app).or_else(dari_env).unwrap_or_default()
}

pub fn status(app: &AppHandle) -> StatusKunci {
    let sumber = if dari_file(app).is_some() {
        "pengaturan"
    } else if dari_env().is_some() {
        "env"
    } else {
        ""
    };
    StatusKunci { ada: !sumber.is_empty(), sumber: sumber.into() }
}

/// Cek bentuk kunci (bukan keabsahannya: itu baru ketahuan saat tersambung ke Gemini).
/// Pesan error tidak memuat isi kunci.
fn periksa(kunci: &str) -> Result<(), String> {
    if kunci.is_empty() {
        return Err("API key masih kosong.".into());
    }
    if !(20..=200).contains(&kunci.len()) {
        return Err("Panjang API key tidak wajar. Pastikan yang disalin hanya kuncinya.".into());
    }
    // Format kunci Gemini ada dua: "AIza..." dan yang lebih baru "AQ.xxxx" (ada titik).
    if !kunci.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.') {
        return Err("API key hanya boleh berisi huruf, angka, '-', '_' dan '.'. Pastikan tidak ada spasi atau tanda kutip.".into());
    }
    Ok(())
}

/// Membersihkan ikutan yang sering ikut saat menyalin kunci: spasi/baris baru (termasuk di tengah),
/// tanda kutip, dan awalan seperti `GEMINI_API_KEY=` dari file .env.
pub fn normalisasi(mentah: &str) -> String {
    let mut k = mentah.trim();
    for awalan in ["GEMINI_API_KEY=", "GEMINI_API_KEY =", "export GEMINI_API_KEY="] {
        if let Some(sisa) = k.strip_prefix(awalan) {
            k = sisa.trim();
        }
    }
    let k = k.trim_matches(|c: char| c == '"' || c == '\'' || c == '`');
    k.chars().filter(|c| !c.is_whitespace()).collect()
}

pub fn simpan(app: &AppHandle, kunci: &str) -> Result<(), String> {
    let kunci = normalisasi(kunci);
    periksa(&kunci)?;
    let path = lokasi(app)?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|e| format!("Gagal membuat folder data aplikasi: {e}"))?;
    }
    fs::write(&path, &kunci).map_err(|e| format!("Gagal menyimpan API key: {e}"))
}

pub fn hapus(app: &AppHandle) -> Result<(), String> {
    match fs::remove_file(lokasi(app)?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Gagal menghapus API key: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::periksa;

    #[test]
    fn bentuk_kunci() {
        assert!(periksa("AIzaSyA1234567890abcdefghijklmnopqrstu").is_ok());
        assert!(periksa("AQ.Contoh0123456789abcdefghijklmnopqrstuv_xyz").is_ok());
        assert!(periksa("").is_err());
        assert!(periksa("pendek").is_err());
        assert!(periksa("AIzaSyA1234567890 abcdefghijklmnopqrst").is_err());
        assert!(periksa("\"AIzaSyA1234567890abcdefghijklmnopqrstu\"").is_err());
    }

    #[test]
    fn normalisasi_salinan() {
        use super::normalisasi;
        let k = "AIzaSyA1234567890abcdefghijklmnopqrstu";
        assert_eq!(normalisasi(&format!("  {k}\n")), k);
        assert_eq!(normalisasi(&format!("GEMINI_API_KEY={k}")), k);
        assert_eq!(normalisasi(&format!("\"{k}\"")), k);
        assert_eq!(normalisasi(&format!("GEMINI_API_KEY=\"{k}\"")), k);
        assert_eq!(normalisasi("AIzaSyA1234567890\r\nabcdefghijklmnopqrstu"), k);
        assert!(periksa(&normalisasi("kunci salah")).is_err());
    }

    #[test]
    fn pesan_error_tanpa_kunci() {
        let k = "AIzaSy!!rahasia1234567890abcdefghij";
        assert!(!periksa(k).unwrap_err().contains("rahasia"));
    }
}
