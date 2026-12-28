<script setup>
import AppIcon from "./AppIcon.vue";

const logoUrl = `${import.meta.env.BASE_URL}logo.svg`;

const headlineWords = [
  { text: "Learn" },
  { text: "a" },
  { text: "language" },
  { text: "by" },
  { text: "talking,", color: "text-jingga" },
  { text: "not", color: "text-kabut" },
  { text: "memorizing.", color: "text-kabut" },
];

const waveHeights = ["h-6", "h-10", "h-8", "h-5", "h-9"];
</script>

<template>
  <section class="mx-auto grid max-w-6xl items-center gap-12 px-6 pb-24 pt-20 md:grid-cols-2 md:pt-28">
    <div>
      <p class="muncul mb-4 inline-flex items-center gap-2 rounded-full border border-lidah/20 bg-lidah/10 px-3 py-1 text-xs text-kabut">
        <span class="h-1.5 w-1.5 rounded-full bg-jingga"></span>
        Voice assistant for Windows
      </p>
      <h1
        class="text-4xl font-bold leading-tight tracking-tight md:text-6xl"
        aria-label="Learn a language by talking, not memorizing."
      >
        <template v-for="(word, i) in headlineWords" :key="i">
          <span
            class="kata"
            :class="word.color"
            :style="{ '--i': i }"
          >{{ word.text }}</span>{{ i < headlineWords.length - 1 ? " " : "" }}
        </template>
      </h1>
      <p class="muncul mt-6 max-w-xl text-lg leading-relaxed text-kabut" style="--tunda: 500ms">
        Say <span class="font-semibold text-gigi">"HELLO FRIEND"</span> and start a conversation with an AI tutor in
        the language you are learning. Each word of the reply is highlighted as it is spoken, with a translation into
        your own language.
      </p>
      <div class="muncul mt-10 flex flex-wrap gap-4" style="--tunda: 650ms">
        <a
          href="https://github.com/ose-id/lingua/releases"
          class="tombol inline-flex items-center gap-2 rounded-xl bg-jingga px-6 py-3 font-semibold text-mulut-dalam hover:-translate-y-0.5 hover:bg-jingga-terang hover:shadow-[0_10px_30px_rgb(232_93_58/0.35)]"
        >
          <AppIcon name="download" class="h-5 w-5" />
          Download for Windows
        </a>
        <a
          href="#how-it-works"
          class="tombol inline-flex items-center gap-2 rounded-xl border border-lidah/25 px-6 py-3 font-semibold hover:border-lidah/60 hover:bg-lidah/10"
        >
          See how it works
        </a>
      </div>
    </div>

    <!-- Logo melayang dengan cincin dan gelombang -->
    <div
      class="muncul relative mx-auto flex aspect-square w-full max-w-80 items-center justify-center md:max-w-[28rem]"
      style="--tunda: 300ms"
    >
      <span class="cincin absolute inset-0 rounded-full border border-jingga/60"></span>
      <span class="cincin absolute inset-0 rounded-full border border-lidah/40"></span>
      <div class="logo-melayang relative">
        <img
          :src="logoUrl"
          alt="Lingua logo"
          class="h-56 w-56 rounded-full shadow-[0_30px_80px_rgb(0_0_0/0.5)] md:h-72 md:w-72"
        />
      </div>
      <div
        class="gelombang absolute -bottom-2 left-1/2 flex h-10 -translate-x-1/2 items-end gap-1.5"
        aria-hidden="true"
      >
        <span v-for="(heightClass, idx) in waveHeights" :key="idx" :class="heightClass"></span>
      </div>
    </div>
  </section>
</template>
