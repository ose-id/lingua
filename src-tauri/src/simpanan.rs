//! Penyimpanan lokal (SQLite) di `%APPDATA%\com.tutorbahasa.desktop\tutor-bahasa.db`.
//!
//! Untuk sekarang hanya tabel `koreksi`. `sesi` (waktu mulai obrolan), `bahasa`, dan `level` ikut disimpan
//! supaya nanti bisa dipakai untuk riwayat sesi dan buku kesalahan.
//!
//! Catatan Rust: `?1`, `?2` di SQL adalah parameter terikat (seperti `?` di query builder Laravel),
//! jadi isi dari model tidak pernah digabung langsung ke SQL.

use std::fs;

use rusqlite::{Connection, params};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::gemini::Koreksi;

const NAMA_FILE: &str = "tutor-bahasa.db";

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KoreksiTersimpan {
    /// Kosong kalau gagal disimpan (kartunya tetap ditampilkan).
    pub id: Option<i64>,
    /// Milidetik sejak 1970.
    pub waktu: i64,
    /// Waktu mulai obrolan tempat koreksi ini muncul.
    pub sesi: i64,
    pub bahasa: String,
    pub level: String,
    pub salah: String,
    pub benar: String,
    pub alasan: String,
}

/// Dibuka per operasi: koreksi jarang datang, jadi tidak perlu menyimpan koneksi.
fn buka(app: &AppHandle) -> Result<Connection, String> {
    let folder = app.path().app_data_dir().map_err(|e| format!("Folder data aplikasi tidak ditemukan: {e}"))?;
    fs::create_dir_all(&folder).map_err(|e| format!("Folder data tidak bisa dibuat: {e}"))?;
    let db = Connection::open(folder.join(NAMA_FILE)).map_err(pesan)?;
    siapkan(&db).map_err(pesan)?;
    Ok(db)
}

fn pesan(e: rusqlite::Error) -> String {
    format!("Penyimpanan bermasalah: {e}")
}

fn siapkan(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS koreksi (
            id     INTEGER PRIMARY KEY AUTOINCREMENT,
            waktu  INTEGER NOT NULL,
            sesi   INTEGER NOT NULL,
            bahasa TEXT NOT NULL,
            level  TEXT NOT NULL,
            salah  TEXT NOT NULL,
            benar  TEXT NOT NULL,
            alasan TEXT NOT NULL
        );",
    )
}

fn sisipkan(db: &Connection, k: &KoreksiTersimpan) -> rusqlite::Result<i64> {
    db.execute(
        "INSERT INTO koreksi (waktu, sesi, bahasa, level, salah, benar, alasan) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![k.waktu, k.sesi, k.bahasa, k.level, k.salah, k.benar, k.alasan],
    )?;
    Ok(db.last_insert_rowid())
}

fn ambil(db: &Connection, batas: u32) -> rusqlite::Result<Vec<KoreksiTersimpan>> {
    let mut q = db.prepare(
        "SELECT id, waktu, sesi, bahasa, level, salah, benar, alasan FROM koreksi ORDER BY id DESC LIMIT ?1",
    )?;
    let baris = q.query_map([batas], |r| {
        Ok(KoreksiTersimpan {
            id: r.get(0)?,
            waktu: r.get(1)?,
            sesi: r.get(2)?,
            bahasa: r.get(3)?,
            level: r.get(4)?,
            salah: r.get(5)?,
            benar: r.get(6)?,
            alasan: r.get(7)?,
        })
    })?;
    baris.collect()
}

/// Simpan koreksi dari satu ucapan. Kalau penyimpanan gagal, koreksi tetap dikembalikan (tanpa id) supaya
/// kartunya masih tampil.
pub fn simpan(app: &AppHandle, waktu: u64, sesi: u64, bahasa: &str, level: &str, daftar: Vec<Koreksi>) -> Vec<KoreksiTersimpan> {
    let db = buka(app).inspect_err(|e| eprintln!("[simpanan] {e}")).ok();
    daftar
        .into_iter()
        .map(|k| {
            let mut baris = KoreksiTersimpan {
                id: None,
                waktu: waktu as i64,
                sesi: sesi as i64,
                bahasa: bahasa.into(),
                level: level.into(),
                salah: k.salah,
                benar: k.benar,
                alasan: k.alasan,
            };
            if let Some(db) = &db {
                match sisipkan(db, &baris) {
                    Ok(id) => baris.id = Some(id),
                    Err(e) => eprintln!("[simpanan] {}", pesan(e)),
                }
            }
            baris
        })
        .collect()
}

/// Koreksi terbaru lebih dulu.
pub fn daftar(app: &AppHandle, batas: u32) -> Result<Vec<KoreksiTersimpan>, String> {
    ambil(&buka(app)?, batas).map_err(pesan)
}

pub fn hapus(app: &AppHandle, id: i64) -> Result<(), String> {
    buka(app)?.execute("DELETE FROM koreksi WHERE id = ?1", [id]).map(|_| ()).map_err(pesan)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contoh(salah: &str) -> KoreksiTersimpan {
        KoreksiTersimpan {
            id: None,
            waktu: 2,
            sesi: 1,
            bahasa: "English".into(),
            level: "B1".into(),
            salah: salah.into(),
            benar: "She doesn't".into(),
            alasan: "Subjek 'she'".into(),
        }
    }

    #[test]
    fn simpan_dan_baca_kembali() {
        let db = Connection::open_in_memory().unwrap();
        siapkan(&db).unwrap();
        siapkan(&db).unwrap(); // aman dipanggil berulang
        sisipkan(&db, &contoh("She don't")).unwrap();
        // Tanda kutip dari ucapan pengguna tidak boleh merusak SQL.
        let id = sisipkan(&db, &contoh("'); DROP TABLE koreksi; --")).unwrap();

        let semua = ambil(&db, 10).unwrap();
        assert_eq!(semua.len(), 2);
        assert_eq!(semua[0], KoreksiTersimpan { id: Some(id), ..contoh("'); DROP TABLE koreksi; --") });
        assert_eq!(ambil(&db, 1).unwrap().len(), 1);
    }
}
