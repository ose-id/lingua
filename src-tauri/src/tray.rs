//! Ikon di system tray (dekat jam): bisukan mikrofon, buka pengaturan, keluar.

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::pendengar::{Pendengar, Status};

/// Disimpan sebagai state Tauri supaya menu dan ikonnya bisa diperbarui saat status berubah.
struct Tray {
    ikon: TrayIcon<Wry>,
    bisu: CheckMenuItem<Wry>,
    normal: Image<'static>,
    redup: Image<'static>,
}

/// Salinan ikon yang lebih transparan, tanda mikrofon tidak aktif.
fn redupkan(ikon: &Image<'_>) -> Image<'static> {
    let mut rgba = ikon.rgba().to_vec();
    for piksel in rgba.chunks_exact_mut(4) {
        piksel[3] = (piksel[3] as u16 * 2 / 5) as u8;
    }
    Image::new_owned(rgba, ikon.width(), ikon.height())
}

pub fn pasang(app: &AppHandle) -> tauri::Result<()> {
    let bisu = CheckMenuItem::with_id(app, "bisu", "Bisukan mikrofon", true, false, None::<&str>)?;
    let pengaturan = MenuItem::with_id(app, "pengaturan", "Pengaturan…", true, None::<&str>)?;
    let keluar = MenuItem::with_id(app, "keluar", "Keluar", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&bisu, &pengaturan, &PredefinedMenuItem::separator(app)?, &keluar])?;

    let normal = match app.default_window_icon() {
        Some(i) => Image::new_owned(i.rgba().to_vec(), i.width(), i.height()),
        None => return Err(tauri::Error::AssetNotFound("ikon aplikasi".into())),
    };
    let redup = redupkan(&normal);
    let ikon = TrayIconBuilder::with_id("utama")
        .icon(normal.clone())
        .tooltip("Tutor Bahasa")
        .menu(&menu)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "bisu" => {
                let p = app.state::<Pendengar>();
                p.atur_bisu(app, !p.bisu());
            }
            "pengaturan" => {
                if let Some(w) = app.get_webview_window("melayang") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
                let _ = app.emit("tray:pengaturan", ());
            }
            "keluar" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    app.manage(Tray { ikon, bisu, normal, redup });
    Ok(())
}

/// Samakan centang, ikon, dan keterangan tray dengan status pendengar.
pub fn perbarui(app: &AppHandle, st: &Status) {
    let Some(t) = app.try_state::<Tray>() else { return };
    let ket = match st.keadaan.as_str() {
        "mendengarkan" if st.mode == "obrolan" => "sedang mengobrol",
        "mendengarkan" => "menunggu wake word",
        "memuat" => "memuat model",
        "bisu" => "mikrofon dibisukan",
        "game" => "dijeda, ada aplikasi layar penuh",
        "error" => "error",
        _ => "tidak mendengarkan",
    };
    let aktif = matches!(st.keadaan.as_str(), "mendengarkan" | "memuat");
    let _ = t.bisu.set_checked(app.state::<Pendengar>().bisu());
    let _ = t.ikon.set_icon(Some(if aktif { t.normal.clone() } else { t.redup.clone() }));
    let _ = t.ikon.set_tooltip(Some(format!("Tutor Bahasa: {ket}")));
}
