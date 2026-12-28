<script setup>
const currentYear = new Date().getFullYear();
</script>

<template>
  <footer class="border-t border-lidah/10">
    <div
      class="mx-auto flex max-w-6xl flex-col items-center justify-between gap-4 px-6 py-8 text-sm text-kabut md:flex-row"
    >
      <p>© {{ currentYear }} ose-id · Lingua</p>
      <p>Built with Tauri, Vue, and Gemini.</p>
    </div>
  </footer>
</template>
