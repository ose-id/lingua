<script setup>
import AppIcon from "./AppIcon.vue";

const logoUrl = `${import.meta.env.BASE_URL}logo.png`;

const headlineWords = [
  { text: "Learn", muted: false },
  { text: "a", muted: false },
  { text: "language", muted: false },
  { text: "by", muted: false },
  { text: "talking,", muted: false },
  { text: "not", muted: true },
  { text: "memorizing.", muted: true },
];

const waveHeights = ["h-6", "h-10", "h-8", "h-5", "h-9"];
</script>

<template>
  <section class="mx-auto grid max-w-6xl items-center gap-12 px-6 pb-24 pt-20 md:grid-cols-2 md:pt-28">
    <div>
      <p class="muncul mb-4 inline-flex items-center gap-2 rounded-full border border-white/10 bg-white/5 px-3 py-1 text-xs text-kabut">
        <span class="h-1.5 w-1.5 rounded-full bg-white"></span>
        Voice assistant for Windows
      </p>
      <h1
        class="text-4xl font-bold leading-tight tracking-tight md:text-6xl"
        aria-label="Learn a language by talking, not memorizing."
      >
        <template v-for="(word, i) in headlineWords" :key="i">
          <span
            class="kata"
            :class="{ 'text-kabut': word.muted }"
            :style="{ '--i': i }"
          >{{ word.text }}</span>{{ i < headlineWords.length - 1 ? " " : "" }}
        </template>
      </h1>
      <p class="muncul mt-6 max-w-xl text-lg leading-relaxed text-kabut" style="--tunda: 500ms">
        Say <span class="font-semibold text-white">"HELLO FRIEND"</span> and start a conversation with an AI tutor in
        the language you are learning. Each word of the reply is highlighted as it is spoken, with a translation into
        your own language.
      </p>
      <div class="muncul mt-10 flex flex-wrap gap-4" style="--tunda: 650ms">
        <a
          href="https://github.com/ose-id/lingua/releases"
          class="tombol inline-flex items-center gap-2 rounded-xl bg-white px-6 py-3 font-semibold text-arang hover:-translate-y-0.5 hover:shadow-[0_10px_30px_rgb(255_255_255/0.15)]"
        >
          <AppIcon name="download" class="h-5 w-5" />
          Download for Windows
        </a>
        <a
          href="#how-it-works"
          class="tombol inline-flex items-center gap-2 rounded-xl border border-white/15 px-6 py-3 font-semibold hover:border-white/40 hover:bg-white/5"
        >
          See how it works
        </a>
      </div>
    </div>

    <!-- Logo melayang dengan cincin dan gelombang -->
    <div
      class="muncul relative mx-auto flex h-80 w-80 items-center justify-center md:h-[28rem] md:w-[28rem]"
      style="--tunda: 300ms"
    >
      <span class="cincin absolute inset-0 rounded-full border border-white/25"></span>
      <span class="cincin absolute inset-0 rounded-full border border-white/20"></span>
      <div class="logo-melayang relative">
        <img
          :src="logoUrl"
          alt="Tutor Bahasa logo"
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
