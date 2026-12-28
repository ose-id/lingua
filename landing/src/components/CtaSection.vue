<script setup>
import AppIcon from "./AppIcon.vue";
</script>

<template>
  <section class="mx-auto max-w-6xl px-6 pb-28">
    <div
      class="muncul relative overflow-hidden rounded-3xl bg-jingga px-8 py-16 text-center text-mulut-dalam md:px-16"
    >
      <div
        class="cincin absolute left-1/2 top-1/2 h-72 w-72 -translate-x-1/2 -translate-y-1/2 rounded-full border border-mulut/40"
        aria-hidden="true"
      ></div>
      <h2 class="relative text-3xl font-bold tracking-tight md:text-4xl">Ready to speak a new language?</h2>
      <p class="relative mx-auto mt-4 max-w-lg">
        Free and open source. Get the latest installer from GitHub.
      </p>
      <div class="relative mt-10 flex flex-wrap justify-center gap-4">
        <a
          href="https://github.com/ose-id/lingua/releases"
          class="tombol inline-flex items-center gap-2 rounded-xl bg-mulut-dalam px-6 py-3 font-semibold text-gigi hover:-translate-y-0.5 hover:bg-mulut"
        >
          <AppIcon name="download" class="h-5 w-5" />
          Download now
        </a>
        <a
          href="https://github.com/ose-id/lingua"
          class="tombol inline-flex items-center gap-2 rounded-xl border border-mulut-dalam/50 px-6 py-3 font-semibold hover:border-mulut-dalam hover:bg-mulut-dalam/10"
        >
          <AppIcon name="github" class="h-5 w-5" />
          View on GitHub
        </a>
      </div>
    </div>
  </section>
</template>
