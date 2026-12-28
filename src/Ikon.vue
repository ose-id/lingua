<script setup>
// Ikon garis untuk tampilan aplikasi (pengganti emoji). Warnanya mengikuti warna teks.
defineProps({ nama: { type: String, required: true } });
const JALUR = {
  kunci: "M15.5 7.5a4 4 0 1 1-3.6 5.7L9 16H7v2H5v2H2v-3l6.3-6.3a4 4 0 0 1 7.2-3.2zM16 11h.01",
  pengaturan: "M4 6h10M18 6h2M4 12h2M10 12h10M4 18h8M16 18h4M16 4v4M8 10v4M14 16v4",
  bahasa: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18",
  terjemahan: "M21 12a8 8 0 0 1-8 8H4l2-3.2A8 8 0 1 1 21 12zM9 10h8M9 14h5",
  mik: "M12 3a3 3 0 0 0-3 3v5a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5 11a7 7 0 0 0 14 0M12 18v3",
  "mik-mati": "M15 10V6a3 3 0 0 0-5.9-.8M9 9v2a3 3 0 0 0 4.6 2.5M5 11a7 7 0 0 0 11 5.7M19 11a7 7 0 0 1-.7 3M12 18v3M4 3l16 18",
  jeda: "M9 6v12M15 6v12",
  koreksi: "M4 20h4L19 9l-4-4L4 16zM13 7l4 4",
  mata: "M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6S2 12 2 12zM12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5",
  "mata-tutup": "M4 4l16 16M10 6.2A10 10 0 0 1 12 6c6.500 0 10 6 10 6a17 17 0 0 1-3 3.600M6.500 7.700A17 17 0 0 0 2 12s3.500 6 10 6a10 10 0 0 0 4.500-1",
};
</script>

<template>
  <svg class="ikon-garis" viewBox="0 0 24 24" aria-hidden="true"><path :d="JALUR[nama]" /></svg>
</template>

<style scoped>
.ikon-garis {
  flex: none;
  width: 18px;
  height: 18px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}
</style>
