// Hitungan posisi jendela melayang (piksel fisik). Acuannya "jangkar" = sudut kiri atas kotak avatar, bukan jendela,
// karena lebar jendela berubah-ubah mengikuti isi. Hasilnya selalu di dalam area kerja monitor (tanpa taskbar).

/** Sisi kotak avatar dalam piksel logis: gambar 96 + jarak 12 di tiap sisi (lihat CSS `.avatar` dan `.isi`). */
export const AVATAR = 120;

// Kalau isinya lebih besar dari layar, tepi kiri/atas yang menang.
const jepit = (nilai, min, maks) => Math.max(min, Math.min(nilai, maks));
const batas = (m) => ({
  kiri: m.workArea.position.x,
  atas: m.workArea.position.y,
  kanan: m.workArea.position.x + m.workArea.size.width,
  bawah: m.workArea.position.y + m.workArea.size.height,
});

/** Monitor tempat avatar berada, atau yang paling dekat kalau avatar di luar semua monitor. */
export function monitorTerdekat(monitors, jangkar) {
  const jarak = (m) => {
    const b = batas(m);
    const x = jangkar.x + (AVATAR * m.scaleFactor) / 2;
    const y = jangkar.y + (AVATAR * m.scaleFactor) / 2;
    return Math.hypot(x - jepit(x, b.kiri, b.kanan), y - jepit(y, b.atas, b.bawah));
  };
  return monitors.reduce((a, b) => (jarak(b) < jarak(a) ? b : a));
}

export function jepitJangkar(jangkar, m) {
  const b = batas(m);
  const sisi = Math.round(AVATAR * m.scaleFactor);
  return { x: jepit(jangkar.x, b.kiri, b.kanan - sisi), y: jepit(jangkar.y, b.atas, b.bawah - sisi) };
}

/** Avatar di separuh kanan layar: gelembung dan panel muncul di kirinya. */
export function sisiAvatar(jangkar, m) {
  const b = batas(m);
  return jangkar.x + (AVATAR * m.scaleFactor) / 2 > (b.kiri + b.kanan) / 2 ? "kanan" : "kiri";
}

/** Posisi jendela berukuran lebar x tinggi (logis) supaya avatar tepat di jangkar dan semuanya masuk layar. */
export function posisiJendela(jangkar, lebar, tinggi, sisi, m) {
  const f = m.scaleFactor;
  const b = batas(m);
  const x = sisi === "kanan" ? jangkar.x - Math.round((lebar - AVATAR) * f) : jangkar.x;
  return {
    x: jepit(x, b.kiri, b.kanan - Math.round(lebar * f)),
    y: jepit(jangkar.y, b.atas, b.bawah - Math.round(tinggi * f)),
  };
}

/** Kebalikan `posisiJendela`: letak avatar dari posisi jendela (dipakai setelah jendela digeser). */
export const jangkarDari = (pos, lebar, sisi, f) => ({
  x: sisi === "kanan" ? pos.x + Math.round((lebar - AVATAR) * f) : pos.x,
  y: pos.y,
});

/** Pojok kanan bawah, dengan sedikit jarak dari tepi. */
export function jangkarBawaan(m) {
  const b = batas(m);
  const jarak = Math.round((AVATAR + 30) * m.scaleFactor);
  return { x: b.kanan - jarak, y: b.bawah - jarak };
}
