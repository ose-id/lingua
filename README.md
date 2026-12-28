# Lingua

Asisten suara desktop untuk latihan bahasa asing lewat percakapan, mirip Google Assistant.
Panggil dengan wake word (misalnya "Hey Tutor"), lalu mengobrol dalam bahasa target. Asisten
menjawab dengan suara dan mencatat koreksi untuk kata atau kalimat yang kurang tepat.

Aplikasi pribadi untuk Windows, tidak didistribusikan. Tidak ada server: semuanya berjalan di
komputer sendiri, kecuali percakapan suara yang memakai Gemini Live API.

## Status

Masih tahap awal. Yang sudah berjalan:

- [x] Proyek Tauri 2 + Vue 3
- [x] Tangkap mikrofon dan konversi ke 16 kHz mono
- [x] Deteksi wake word lokal (sherpa-onnx), tampil di jendela aplikasi dengan bunyi "ding"
- [x] Mode obrolan: mulai dengan wake word, selesai dengan kata stop, diam, atau tombol (belum ada AI yang menjawab)
- [ ] Percakapan suara dengan Gemini Live (sudah tersambung, menunggu tes dengan suara sendiri)
- [ ] Kartu koreksi (sudah dibuat dan disimpan ke SQLite, menunggu tes dengan suara sendiri)
- [ ] Transkrip dan jendela melayang (sudah dibuat, menunggu konfirmasi)
- [ ] Ikon tray, bisukan mikrofon, mode game (sudah dibuat, menunggu tes dengan game sungguhan)
- [ ] Riwayat dan progres belajar (SQLite)

Jendela aplikasi saat ini berisi halaman tes wake word. Rencana lengkap ada di [CLAUDE.md](CLAUDE.md).

## Cara kerja

1. **Wake word (lokal):** mikrofon terus didengarkan oleh model kecil di komputer sendiri.
   Audio tidak dikirim ke mana pun sebelum wake word terdeteksi.
2. **Obrolan (cloud):** setelah wake word terdeteksi, audio dialirkan ke Gemini Live, lalu jawabannya diputar.
3. **Koreksi:** Gemini memanggil fungsi `catat_koreksi` setiap menemukan kesalahan. Koreksinya tampil sebagai kartu dan disimpan.

| Bagian | Teknologi |
|---|---|
| Aplikasi desktop | Tauri 2 (Rust) + Vue 3 (JavaScript, Vite) |
| Mikrofon | `cpal` |
| Wake word | sherpa-onnx keyword spotting, model GigaSpeech bahasa Inggris (int8, ±5 MB) |
| Percakapan | Gemini Live API |
| Penyimpanan | SQLite |

## Kebutuhan (laptop pengembangan)

- Windows 10/11 64-bit
- [Rust](https://rustup.rs/) (toolchain `stable-x86_64-pc-windows-msvc`)
- Visual Studio Build Tools dengan komponen "Desktop development with C++"
- [Node.js](https://nodejs.org/)
- WebView2 (biasanya sudah ada di Windows 11)
- Koneksi internet saat build pertama. Crate `sherpa-onnx` mengunduh library statis (±128 MB) dari GitHub ke folder `target/`

Komputer yang hanya memakai aplikasi cukup memasang installer hasil build.

## Persiapan

```powershell
cd C:\laragon\www\tutor-bahasa
npm install
Copy-Item .env.example .env
```

Isi `GEMINI_API_KEY` di `.env` (dapatkan di https://aistudio.google.com/apikey). File `.env` tidak ikut ke git
dan tidak ikut ke installer. Ini opsional: API key juga bisa diisi lewat panel Pengaturan (lihat bawah), dan yang
diisi di Pengaturan didahulukan. `.env` hanya dibaca di `npm run tauri dev`; hasil `npm run tauri build` tidak pernah
membacanya, walaupun `.exe`-nya dijalankan dari folder proyek ini.

File model wake word di `src-tauri/resources/kws/` juga tidak ikut ke git. Kalau folder itu kosong,
unduh modelnya sesuai petunjuk di [src-tauri/resources/kws/README.md](src-tauri/resources/kws/README.md).

## Menjalankan

```powershell
npm run tauri dev
```

Membuka jendela aplikasi dalam mode pengembangan. Perubahan di `src/` (Vue) langsung terlihat, sedangkan
perubahan di `src-tauri/` (Rust) memicu compile ulang.

Aplikasi muncul sebagai **avatar bundar kecil** yang melayang di atas jendela lain (pojok kanan bawah saat pertama kali).
Klik avatar untuk membuka menu beranimasi: **Pengaturan**, **Ganti bahasa** (Inggris, Jepang, Korea, Mandarin,
Arab, Prancis, Jerman, Spanyol), dan meteran **token hari ini**. Tekan lalu geser untuk memindahkan avatar;
kalau dilepas di luar layar, avatar kembali ke tepi terdekat.
Klik kanan membuka menu Windows: **Pengaturan…**, **Akhiri obrolan**, **Bisukan/Nyalakan mikrofon**, dan **Keluar**. Saat AI bicara, ucapannya muncul
di gelembung teks di samping avatar. Warna cincin avatar menunjukkan keadaan: hijau = mendengarkan Anda,
biru berdenyut = AI bicara, abu-abu = tidak mendengarkan, merah = error.
Selama AI bicara, kata yang sedang diucapkan disorot di gelembung, begitu juga terjemahannya di bawahnya (perkiraan
sejajar, karena terjemahan tidak punya waktu per kata). Bahasa terjemahan diganti atau dimatikan lewat menu avatar
**Terjemahan** (Indonesia, Inggris, Jawa, Sunda, Melayu, Mati) atau di Pengaturan. Teks panjang bisa digulir dengan roda
mouse; selama mouse di atas gelembung, gelembung tidak hilang. Tutor hanya melayani latihan percakapan: permintaan lain seperti
menulis kode ditolak dengan sopan, lalu AI mengajak kembali mengobrol.

Aplikasi langsung masuk mode **siaga** dan mendengarkan wake word (default **"HELLO FRIEND"**):

1. **Siaga:** ucapkan wake word. Bunyi "ding" naik dan cincin avatar menyala (di panel Pengaturan status jadi **Mode obrolan**).
2. **Mode obrolan:** aplikasi menyambung ke Gemini (±1 detik), lalu silakan bicara dalam bahasa target. AI menjawab dengan
   suara, dan transkrip kedua pihak muncul di kartu **Percakapan**. Memakai headphone, Anda bisa memotong AI kapan saja.
   Kalau memakai speaker (dikenali otomatis, bisa diubah di **Suara AI keluar lewat**), mikrofon ditahan selama AI bicara supaya AI tidak mendengar suaranya sendiri
   (konsekuensinya AI tidak bisa dipotong). Audio hanya dikirim ke Gemini di mode ini.
3. **Selesai:** bilang saja ke AI bahwa Anda ingin berhenti ("stop", "goodbye", "udah dulu ya"); AI berpamitan lalu
   obrolan ditutup. Bisa juga dengan kata stop cadangan (default **"STOP"**, dideteksi lokal), diam selama waktu yang diatur
   (default 15 detik), atau klik **Akhiri obrolan**. Bunyi "dong" turun, lalu aplikasi kembali ke siaga.

Panel **Pengaturan** dibagi jadi lima tab:

- **Obrolan:** status, meteran suara, tombol mulai/akhiri/bisukan, transkrip percakapan, dan **Riwayat** (kapan obrolan
  dimulai dan selesai, beserta alasannya). Garis kuning tipis di meteran adalah batas "dianggap bicara" (derau latar + 10 dB);
  selama suara melewati garis itu, hitungan diam diulang dari nol. **overrun** muncul kalau audio mic sempat terputus karena CPU sibuk.
- **Koreksi:** daftar koreksi yang tersimpan.
- **Belajar:** bahasa, level, terjemahan, dan pencatatan koreksi.
- **Suara:** mikrofon, keluaran suara, suara AI, wake word, dan durasi diam. Ambang, skor, dan kata stop cadangan ada di
  **Lanjutan**, bersama token hasil pecahan tiap kata supaya mudah memilih kata.
- **Aplikasi:** API key, pembaruan, pemakaian token dan **batas token harian**, gambar avatar, mode game, dan model Gemini.
  Kalau batas token tercapai, obrolan dihentikan dan wake word ditolak sampai kuota direset (tengah malam waktu Pasifik,
  ±15.00 WIB). Setiap giliran, seluruh riwayat obrolan dihitung ulang, jadi obrolan panjang makin boros.

Perubahan di Belajar, Suara, dan Aplikasi baru berlaku setelah klik **Terapkan** di bagian bawah panel; di sana juga
terlihat kalau masih ada perubahan yang belum diterapkan. Batas token, API key, dan gambar avatar langsung tersimpan.

Tips memilih kata: pakai kata bahasa Inggris yang dikenal model. Kata yang dipecah jadi huruf per huruf
(misalnya `TUTOR` → `▁T U T OR`) sulit dikenali. Contoh yang terpecah rapi: `HELLO FRIEND` → `▁HE LL O ▁FRIEND`.

### Tes wake word di terminal

Program terminal tetap tersedia, terutama untuk tes dari file WAV dan tes salah deteksi selama waktu tertentu.
Jalankan dari folder `src-tauri`:

| Perintah | Fungsi |
|---|---|
| `cargo run --example tes_wakeword -- --daftar` | Daftar mikrofon |
| `cargo run --example tes_wakeword -- --rekam 5` | Rekam 5 detik ke `rekaman_16k.wav` untuk mengecek suara mic |
| `cargo run --example tes_wakeword` | Dengarkan mic dan deteksi "HEY TUTOR" (ganti dengan `--kata`) |
| `cargo run --example tes_wakeword -- --kata "OK BUDDY"` | Pakai wake word lain. `--kata` boleh diulang |
| `cargo run --example tes_wakeword -- --detik 600` | Jalan 10 menit lalu tampilkan ringkasan, untuk tes salah deteksi saat main game |
| `cargo run --example tes_wakeword -- --wav file.wav` | Deteksi dari file WAV 16 kHz, tanpa mic |
| `cargo run --example tes_gemini` | Tes Gemini tanpa mic: kirim satu kalimat teks, putar jawaban suara, cetak transkrip |
| `cargo run --example tes_gemini -- --wav file.wav` | Kirim file WAV 16 kHz sebagai suara, cek transkripnya |
| `cargo run --example cek_mic` | Diagnosis mic: level dan korelasi tiap kanal (cek kanal yang saling meniadakan) |

Opsi tambahan: `--mic <potongan nama>`, `--ambang <0..1>` (default 0.25, makin tinggi makin jarang salah deteksi),
`--skor <angka>` (default 1.0, makin tinggi makin mudah terdeteksi).

Tips wake word: pakai kata bahasa Inggris, sebaiknya tiga suku kata atau lebih, dan jangan kata yang
sering muncul di game atau obrolan sehari-hari. Hanya huruf A–Z yang didukung.

### Unit test

```powershell
cd src-tauri
cargo test --lib
```

## Build installer (.exe)

Dikerjakan di laptop pengembangan. Komputer pemakai tidak perlu Rust, Node.js, atau Build Tools.

1. Pastikan file model wake word ada di `src-tauri/resources/kws/` (lihat Persiapan). File ini dimasukkan ke installer.
2. Jalankan:

   ```powershell
   cd C:\laragon\www\tutor-bahasa
   npm run tauri build
   ```

   Build pertama lama (compile mode release, ±10–20 menit) dan butuh internet: Tauri mengunduh alat pembuat installer
   (NSIS dan WiX) sekali saja. Kalau hanya butuh installer `.exe`:

   ```powershell
   npm run tauri build -- --bundles nsis
   ```

3. Hasilnya:
   - `src-tauri/target/release/bundle/nsis/Lingua_<versi>_x64-setup.exe`: installer `.exe` (yang biasanya dibagikan)
   - `src-tauri/target/release/bundle/msi/Lingua_<versi>_x64_en-US.msi`: installer `.msi`
   - `src-tauri/target/release/tutor-bahasa.exe`: program tanpa installer (butuh folder `resources` di sebelahnya, jadi
     lebih baik pakai installer)

   Versi di nama file diambil dari `version` di `src-tauri/tauri.conf.json`.

Folder `target/` bisa membengkak hingga beberapa GB, jadi sesekali jalankan `cargo clean` di `src-tauri`.

### Memakai di komputer lain

1. Salin installer `...-setup.exe` ke komputer itu, lalu jalankan. Windows SmartScreen mungkin memperingatkan karena
   installer tidak ditandatangani: klik **More info → Run anyway**.
2. Buka aplikasinya. Selama API key belum diisi, aplikasi **tidak bisa dipakai**: mic tidak dibuka, avatar abu-abu
   dengan peringatan kuning, dan panel Pengaturan terbuka sendiri di tab **Aplikasi**, pada kartu **API key Gemini**.
3. Di kartu itu klik link **Google AI Studio**, buat API key dengan akun Google sendiri, salin, tempel, lalu klik
   **Simpan**. Aplikasi langsung mulai mendengarkan.
4. Ucapkan wake word (default "HELLO FRIEND") dan mulai mengobrol.

API key disimpan sebagai teks di `%APPDATA%\com.tutorbahasa.desktop\gemini_api_key`, hanya untuk akun Windows itu, dan
tidak pernah ditampilkan lagi oleh aplikasi. Untuk menghapusnya: Pengaturan → Aplikasi → **Hapus dari komputer ini**.
Pemakaian token dihitung ke kuota akun Google pemilik kunci. Installer tidak pernah berisi API key.

## Rilis dan pembaruan otomatis

Aplikasi memeriksa pembaruan dari `latest.json` di release terbaru GitHub (tombol **Periksa pembaruan** di Pengaturan → Aplikasi).
Paket pembaruan ditandatangani dengan **kunci updater** (gratis, berbeda dari sertifikat Windows).

**Kunci privat** ada di `%USERPROFILE%\.tauri\tutor-bahasa.key`. JANGAN dikomit atau dibagikan. Kalau hilang, pemakai
tidak bisa menerima pembaruan lagi dan harus memasang ulang. Kunci publiknya sudah ada di `tauri.conf.json`.

Rilis versi baru:
1. Naikkan `version` di `package.json`, `src-tauri/tauri.conf.json`, dan `src-tauri/Cargo.toml` (harus sama).
2. Commit, lalu buat dan dorong tag: `git tag v0.1.1` dan `git push origin v0.1.1`.
3. Workflow **Release** membangun dan menandatangani installer, lalu membuat **draft** release berisi installer dan `latest.json`.
4. Periksa draft-nya, lalu klik **Publish**. Setelah itu aplikasi yang sudah terpasang akan menemukan pembaruan.

Secret yang harus ada di GitHub (Settings → Secrets and variables → Actions):
- `TAURI_SIGNING_PRIVATE_KEY`: isi file `tutor-bahasa.key`
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: kosongkan (kunci dibuat tanpa password)

Build installer di komputer sendiri juga butuh kunci itu. Isi variabelnya dengan ISI file, bukan alamatnya:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content $HOME\.tauri\tutor-bahasa.key -Raw
```

## Landing page (GitHub Pages)

Landing page ada di folder `landing/`, sebagai workspace npm di repo yang sama. Dibuat dengan Vue 3, Vite, dan Tailwind CSS v4, dengan warna dari logo (jingga `#e85d3a`, cokelat `#2a120c`, merah muda `#ff9d8a`, dan putih).

```powershell
npm run landing:dev     # pratinjau di http://localhost:5173
npm run landing:build   # hasil di landing/dist
```

Diterbitkan otomatis oleh `.github/workflows/pages.yml` setiap ada push ke `main` yang menyentuh `landing/`.
Sekali saja: di GitHub, buka Settings → Pages, lalu pilih Source: **GitHub Actions**. Alamatnya
https://lingua.ose.web.id/ (`base: "/"` di `landing/vite.config.js`).

## Struktur folder

```
tutor-bahasa/
├── src/Melayang.vue            Jendela avatar melayang
├── src/Pengaturan.vue          Panel pengaturan (lima tab)
├── src/posisi.js               Hitungan posisi avatar supaya tidak keluar layar
├── src/pengaturan.js           Pengaturan bersama kedua jendela
├── src/pemakaian.js            Hitungan token harian
├── src/TeksAi.vue              Teks AI dengan sorotan kata yang sedang diucapkan
├── src/Ikon.vue                Ikon SVG tampilan
├── src/KartuKoreksi.vue        Kartu koreksi (salah dicoret, versi benar, alasan)
├── src/posisiAi.js             Posisi audio AI untuk sorotan
├── src-tauri/
│   ├── src/
│   │   ├── mic.rs              Tangkap mikrofon, ubah ke 16 kHz mono
│   │   ├── wakeword.rs         Deteksi wake word (sherpa-onnx)
│   │   ├── sentencepiece.rs    Ubah teks wake word jadi token model
│   │   ├── pendengar.rs        Thread pendengar: mode siaga/obrolan, kirim event ke tampilan
│   │   ├── gemini.rs           Sesi Gemini Live (WebSocket)
│   │   ├── kunci.rs            API key Gemini pemakai (disimpan di AppData)
│   │   ├── simpanan.rs         Koreksi tersimpan (SQLite di AppData)
│   │   ├── tray.rs             Ikon di dekat jam dan menunya
│   │   ├── game.rs             Jeda otomatis saat ada aplikasi layar penuh
│   │   ├── speaker.rs          Putar suara jawaban AI
│   │   └── lib.rs              Titik masuk aplikasi Tauri
│   ├── examples/
│   │   ├── tes_wakeword.rs     Program tes wake word di terminal
│   │   ├── tes_gemini.rs       Program tes Gemini Live di terminal
│   │   └── cek_mic.rs          Diagnosis kanal mikrofon
│   ├── resources/kws/          File model wake word (tidak masuk git)
│   └── tauri.conf.json         Konfigurasi aplikasi
├── .env.example                Contoh kunci API
└── CLAUDE.md                   Spesifikasi dan rencana lengkap
```
