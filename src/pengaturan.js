// Pengaturan dipakai bersama oleh jendela melayang dan jendela pengaturan.
// Sementara disimpan di localStorage (satu penyimpanan untuk semua jendela), nanti pindah ke file pengaturan.
// Nama field memakai snake_case karena dikirim apa adanya ke struct `Pengaturan` di Rust.
import { invoke } from "@tauri-apps/api/core";

const KUNCI = "tutor-bahasa:pengaturan";
const KUNCI_AVATAR = "tutor-bahasa:avatar";

export const BAWAAN = {
  kata: ["HELLO FRIEND"],
  kata_stop: ["STOP"],
  diam_detik: 15,
  ambang: 0.25,
  skor: 1.0,
  mic: "",
  model: "gemini-4-live",
  suara: "Kore",
  bahasa: "English",
  level: "B1",
  keluaran: "otomatis", // "otomatis" | "speaker" | "headphone"
  terjemahan: true,
  bahasa_terjemahan: "Indonesian",
  koreksi: true,
  mode_game: true,
  // Hanya dipakai tampilan (Rust mengabaikannya). 0 = tanpa batas.
  batas_token_harian: 1_000_000,
};

// Bahasa yang bisa dipilih cepat dari menu avatar. `nama` dipakai di instruksi untuk Gemini (bahasa Inggris).
export const BAHASA = [
  { nama: "English", label: "Inggris" },
  { nama: "Japanese", label: "Jepang" },
  { nama: "Korean", label: "Korea" },
  { nama: "Mandarin Chinese", label: "Mandarin" },
  { nama: "Arabic", label: "Arab" },
  { nama: "French", label: "Prancis" },
  { nama: "German", label: "Jerman" },
  { nama: "Spanish", label: "Spanyol" },
];
export const labelBahasa = (nama) => BAHASA.find((b) => b.nama === nama)?.label ?? nama;

// Bahasa terjemahan ucapan AI (bahasa yang dipahami pengguna). `nama` dikirim ke Gemini.
export const BAHASA_TERJEMAHAN = [
  { nama: "Indonesian", label: "Indonesia" },
  { nama: "English", label: "Inggris" },
  { nama: "Javanese", label: "Jawa" },
  { nama: "Sundanese", label: "Sunda" },
  { nama: "Malay", label: "Melayu" },
];
export const labelTerjemahan = (nama) => BAHASA_TERJEMAHAN.find((b) => b.nama === nama)?.label ?? nama;

export function muat() {
  const { pakai_speaker, ...tersimpan } = JSON.parse(localStorage.getItem(KUNCI) || "{}");
  // Versi lama memakai centang "pakai_speaker".
  if (pakai_speaker && !tersimpan.keluaran) tersimpan.keluaran = "speaker";
  return { ...BAWAAN, ...tersimpan };
}
export const simpan = (p) => localStorage.setItem(KUNCI, JSON.stringify(p));

/** Backend sudah memegang pengaturan (mendengarkan, dibisukan, atau dijeda): perubahan harus dikirim lagi. */
export const sudahDimulai = (keadaan) => ["memuat", "mendengarkan", "bisu", "game"].includes(keadaan);

/** Mulai (ulang) mendengarkan dengan pengaturan ini. */
export const terapkan = (p) => invoke("mulai_mendengar", { pengaturan: { ...p, mic: p.mic || null } });

// Gambar avatar sendiri (data URL). Kosong = avatar bawaan.
export const muatAvatar = () => localStorage.getItem(KUNCI_AVATAR) || "";
export function simpanAvatar(dataUrl) {
  if (dataUrl) localStorage.setItem(KUNCI_AVATAR, dataUrl);
  else localStorage.removeItem(KUNCI_AVATAR);
}

/** Event antarjendela: pengaturan disimpan dari jendela lain (misalnya bahasa diganti dari menu avatar). */
export const EVENT_PENGATURAN = "tampilan:pengaturan";

/** Event yang dikirim jendela pengaturan saat avatar diganti. */
export const EVENT_AVATAR = "tampilan:avatar";
