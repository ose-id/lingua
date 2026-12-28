fn main() {
    // Tanpa ini, mengganti ikon tidak memicu build ulang dan .exe tetap memakai ikon lama.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build()
}
