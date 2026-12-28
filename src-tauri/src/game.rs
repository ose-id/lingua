//! Mode game: memantau apakah ada aplikasi layar penuh, lalu menjeda pendengar (lihat `Pendengar::atur_game`).
//!
//! Windows tidak membedakan game dan aplikasi layar penuh lain, jadi video layar penuh juga membuat jeda.

use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::pendengar::Pendengar;

const SELANG: Duration = Duration::from_secs(2);

/// `SHQueryUserNotificationState`: status yang dipakai Windows untuk menahan notifikasi.
/// Dites 2026-12-28: jendela tanpa bingkai seukuran layar dilaporkan sebagai BUSY.
#[cfg(windows)]
fn ada_layar_penuh() -> bool {
    use windows_sys::Win32::UI::Shell::{QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
    let mut status = 0;
    // unsafe: memanggil fungsi C milik Windows; hanya menulis satu angka ke `status`.
    let hasil = unsafe { SHQueryUserNotificationState(&mut status) };
    hasil == 0 && matches!(status, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN)
}

#[cfg(not(windows))]
fn ada_layar_penuh() -> bool {
    false
}

/// Menyaring perubahan sesaat (misalnya Alt+Tab): baru berubah setelah dua pemeriksaan berturut-turut sama.
#[derive(Default)]
struct Penyaring {
    tetap: bool,
    sebelumnya: bool,
}

impl Penyaring {
    fn masukkan(&mut self, sekarang: bool) -> bool {
        if sekarang == self.sebelumnya {
            self.tetap = sekarang;
        }
        self.sebelumnya = sekarang;
        self.tetap
    }
}

pub fn pantau(app: AppHandle) {
    std::thread::spawn(move || {
        let mut saring = Penyaring::default();
        loop {
            let ada = saring.masukkan(ada_layar_penuh());
            app.state::<Pendengar>().atur_game(&app, ada);
            std::thread::sleep(SELANG);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perubahan_sesaat_diabaikan() {
        let mut s = Penyaring::default();
        let masuk = [false, true, false, true, true, false, true, false, false];
        let hasil: Vec<bool> = masuk.iter().map(|&m| s.masukkan(m)).collect();
        assert_eq!(hasil, [false, false, false, false, true, true, true, true, false]);
    }
}
