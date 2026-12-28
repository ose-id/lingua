<script setup>
const logoUrl = `${import.meta.env.BASE_URL}logo.svg`;

// Di HP hanya GitHub yang tampil: tautan lain menuju bagian halaman yang sama dan tidak muat kalau font HP lebar.
const links = [
  { label: "Features", href: "#features", wideOnly: true },
  { label: "How it works", href: "#how-it-works", wideOnly: true },
  { label: "GitHub", href: "https://github.com/ose-id/lingua" },
];
</script>

<template>
  <header class="sticky top-0 z-20 border-b border-lidah/10 bg-mulut-dalam/70 backdrop-blur-md">
    <nav class="mx-auto flex max-w-6xl items-center justify-between gap-4 px-6 py-4">
      <a href="#" class="flex shrink-0 items-center gap-3">
        <img :src="logoUrl" alt="" class="h-9 w-9 rounded-full" />
        <span class="font-semibold tracking-tight">Lingua</span>
      </a>
      <div class="flex items-center gap-6 text-sm text-kabut">
        <a
          v-for="link in links"
          :key="link.href"
          :href="link.href"
          class="tombol whitespace-nowrap hover:text-lidah"
          :class="{ 'max-sm:hidden': link.wideOnly }"
        >
          {{ link.label }}
        </a>
      </div>
    </nav>
  </header>
</template>
