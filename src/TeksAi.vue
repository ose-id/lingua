<script setup>
// Teks ucapan AI dengan sorotan kata yang sedang diucapkan (seperti karaoke).
//
// Transkrip datang sepotong-sepotong; tiap potongan membawa `mulai` = posisi audio (detik) tempat potongan itu
// mulai terdengar. Kata-kata di dalam satu potongan dibagi rata sampai potongan berikutnya (atau `akhir`).
// `posisi` = posisi audio yang sedang diputar, dari event `wakeword:level`.
import { computed, nextTick, ref, watch } from "vue";

const props = defineProps({
  potongan: { type: Array, required: true }, // [{ teks, mulai }]
  akhir: { type: Number, default: null }, // posisi audio di akhir jawaban (setelah giliran selesai)
  posisi: { type: Number, default: 0 },
  sorot: { type: Boolean, default: true }, // false = tampilkan biasa (jawaban lama)
  gulir: { type: Boolean, default: false }, // gulir otomatis supaya kata yang diucapkan terlihat
});

// Intl.Segmenter memecah kata dengan benar juga untuk bahasa tanpa spasi (Jepang, Mandarin).
const pemecah = new Intl.Segmenter(undefined, { granularity: "word" });
const DETIK_PER_KATA = 0.32; // perkiraan sebelum akhir jawaban diketahui

const kata = computed(() => {
  const hasil = [];
  const ps = props.potongan;
  ps.forEach((p, i) => {
    const bagian = [...pemecah.segment(p.teks)];
    const jumlah = bagian.filter((b) => b.isWordLike).length;
    const akhir = i + 1 < ps.length ? ps[i + 1].mulai : (props.akhir ?? p.mulai + jumlah * DETIK_PER_KATA);
    const durasi = Math.max(0, akhir - p.mulai) / Math.max(1, jumlah);
    let k = 0;
    for (const b of bagian) {
      if (!b.isWordLike) {
        hasil.push({ teks: b.segment }); // spasi dan tanda baca ikut kata sebelumnya
        continue;
      }
      hasil.push({ teks: b.segment, t0: p.mulai + durasi * k, t1: p.mulai + durasi * (k + 1) });
      k++;
    }
  });
  return hasil;
});

function kelas(k) {
  if (!props.sorot || k.t0 === undefined) return "";
  if (props.posisi >= k.t1) return "sudah";
  if (props.posisi >= k.t0) return "sekarang";
  return "belum";
}

// Indeks kata yang sedang diucapkan, untuk menggulir.
const indeksSekarang = computed(() => kata.value.findIndex((k) => k.t0 !== undefined && props.posisi >= k.t0 && props.posisi < k.t1));
const el = ref(null);
watch(indeksSekarang, async (i) => {
  if (!props.gulir || i < 0) return;
  await nextTick();
  const span = el.value?.children[i];
  if (!span) return;
  // Gulir hanya kotak teksnya (scrollIntoView bisa ikut menggeser halaman).
  const bawah = span.offsetTop + span.offsetHeight - el.value.clientHeight;
  if (bawah > el.value.scrollTop) el.value.scrollTop = bawah + 2;
});
defineExpose({ el });
</script>

<template>
  <p ref="el" class="teks-ai"><span v-for="(k, i) in kata" :key="i" :class="kelas(k)">{{ k.teks }}</span></p>
</template>

<style scoped>
.teks-ai {
  margin: 0;
  white-space: pre-wrap;
}
span {
  transition:
    color 0.15s,
    background 0.15s;
  border-radius: 4px;
}
.belum {
  opacity: 0.45;
}
.sekarang {
  background: color-mix(in srgb, #5b8cff 35%, transparent);
  box-shadow: 0 0 0 2px color-mix(in srgb, #5b8cff 35%, transparent);
}
</style>
