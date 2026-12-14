<script setup>
const logoUrl = `${import.meta.env.BASE_URL}logo.png`;

const links = [
  { label: "Features", href: "#features" },
  { label: "How it works", href: "#how-it-works" },
  { label: "GitHub", href: "https://github.com/ose-id/lingua" },
];
</script>

<template>
  <header class="sticky top-0 z-20 border-b border-white/5 bg-arang-dalam/60 backdrop-blur-md">
    <nav class="mx-auto flex max-w-6xl items-center justify-between px-6 py-4">
      <a href="#" class="flex items-center gap-3">
        <img :src="logoUrl" alt="" class="h-9 w-9 rounded-full" />
        <span class="font-semibold tracking-tight">Tutor Bahasa</span>
      </a>
      <div class="flex items-center gap-6 text-sm text-kabut">
        <a
          v-for="link in links"
          :key="link.href"
          :href="link.href"
          class="tombol hover:text-white"
        >
          {{ link.label }}
        </a>
      </div>
    </nav>
  </header>
</template>
