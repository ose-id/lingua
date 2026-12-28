<script setup>
// Satu koreksi: ucapan yang salah dicoret, versi benar ditandai, lalu alasan singkat.
// Dipakai di gelembung avatar dan di panel Pengaturan. Slot = tombol tambahan (misalnya hapus).
defineProps({ koreksi: { type: Object, required: true } });
</script>

<template>
  <div class="koreksi">
    <div class="isi-koreksi">
      <p class="kalimat">
        <del>{{ koreksi.salah }}</del>
        <svg viewBox="0 0 16 16" aria-label="menjadi"><path d="M2 8h11M9 4l4 4-4 4" /></svg>
        <ins>{{ koreksi.benar }}</ins>
      </p>
      <p v-if="koreksi.alasan" class="alasan">{{ koreksi.alasan }}</p>
    </div>
    <slot />
  </div>
</template>

<style scoped>
.koreksi {
  --merah-koreksi: #b42318;
  --hijau-koreksi: #16794a;
  display: flex;
  align-items: flex-start;
  gap: 8px;
  line-height: 1.4;
  user-select: text;
}
.isi-koreksi {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}
p {
  margin: 0;
}
del {
  color: var(--merah-koreksi);
}
ins {
  padding: 0 4px;
  border-radius: 4px;
  background: color-mix(in srgb, var(--hijau-koreksi) 15%, transparent);
  color: var(--hijau-koreksi);
  font-weight: 600;
  text-decoration: none;
}
svg {
  width: 12px;
  height: 12px;
  margin: 0 5px;
  vertical-align: -1px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
  opacity: 0.6;
}
.alasan {
  margin-top: 2px;
  font-size: 12.5px;
  opacity: 0.75;
}
@media (prefers-color-scheme: dark) {
  .koreksi {
    --merah-koreksi: #ff9b9b;
    --hijau-koreksi: #5fdc97;
  }
}
</style>
