// Posisi audio AI yang sedang diputar (detik), untuk sorotan kata.
// Rust mengirimnya 10x per detik lewat `wakeword:level`; di antaranya posisi dimajukan sendiri
// dengan requestAnimationFrame supaya sorotan bergerak halus. Hanya berjalan selama AI bersuara.
import { onUnmounted, ref } from "vue";

export function pakaiPosisiAi() {
  const posisi = ref(0);
  let dasar = 0;
  let waktu = 0;
  let jalan = false;
  let raf = 0;

  function langkah() {
    // Maju maksimal 0,15 detik dari kabar terakhir, supaya tidak mendahului audio saat antrean habis.
    posisi.value = dasar + Math.min(0.15, (performance.now() - waktu) / 1000);
    raf = jalan ? requestAnimationFrame(langkah) : 0;
  }

  /** Panggil dengan payload `wakeword:level`. */
  function perbarui(level) {
    const maju = level.posisi_ai > dasar;
    dasar = level.posisi_ai;
    waktu = performance.now();
    jalan = level.ai && maju;
    posisi.value = dasar;
    if (jalan && !raf) raf = requestAnimationFrame(langkah);
  }

  onUnmounted(() => cancelAnimationFrame(raf));
  return { posisi, perbarui };
}
