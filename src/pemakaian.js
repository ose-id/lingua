// Pemakaian token Gemini per hari, disimpan di localStorage (nanti pindah ke SQLite).
// Hanya jendela melayang yang menulis; jendela pengaturan membaca dan mendengarkan EVENT_PEMAKAIAN.
//
// Kuota harian Gemini API direset tengah malam waktu Pasifik (sekitar pukul 15.00/16.00 WIB),
// jadi "hari" di sini memakai tanggal di zona waktu itu.

const KUNCI = "tutor-bahasa:pemakaian";
export const EVENT_PEMAKAIAN = "tampilan:pemakaian";

export const tanggalPasifik = () =>
  new Intl.DateTimeFormat("en-CA", { timeZone: "America/Los_Angeles" }).format(new Date());

const kosong = () => ({ tanggal: tanggalPasifik(), masuk: 0, keluar: 0, sesi: 0 });

/** Pemakaian hari ini (otomatis nol lagi kalau sudah ganti hari). */
export function muatPemakaian() {
  const p = JSON.parse(localStorage.getItem(KUNCI) || "null");
  return p && p.tanggal === tanggalPasifik() ? p : kosong();
}
export const simpanPemakaian = (p) => localStorage.setItem(KUNCI, JSON.stringify(p));
export const totalToken = (p) => p.masuk + p.keluar;

/** 12345 -> "12,3 rb", 1500000 -> "1,5 jt" */
export function ringkas(n) {
  const f = (x) => x.toLocaleString("id-ID", { maximumFractionDigits: 1 });
  if (n >= 1e6) return `${f(n / 1e6)} jt`;
  if (n >= 1e3) return `${f(n / 1e3)} rb`;
  return String(n);
}

/** Jam reset kuota (tengah malam Pasifik) dalam waktu lokal, misalnya "15.00". */
export function jamReset() {
  const sekarang = new Date();
  // Selisih jam Pasifik terhadap UTC hari ini (-8 atau -7 saat musim panas).
  const jamPasifik = Number(
    new Intl.DateTimeFormat("en-US", { timeZone: "America/Los_Angeles", hour: "numeric", hourCycle: "h23" }).format(sekarang),
  );
  const selisih = ((jamPasifik - sekarang.getUTCHours() + 36) % 24) - 12;
  const reset = new Date(Date.UTC(2000, 0, 1, -selisih, 0));
  return reset.toLocaleTimeString("id-ID", { hour: "2-digit", minute: "2-digit" });
}
