<script setup>
import AppIcon from "./AppIcon.vue";
</script>

<template>
  <section class="mx-auto max-w-6xl px-6 pb-28">
    <div
      class="muncul relative overflow-hidden rounded-3xl border border-white/10 bg-arang px-8 py-16 text-center md:px-16"
    >
      <div
        class="cincin absolute left-1/2 top-1/2 h-72 w-72 -translate-x-1/2 -translate-y-1/2 rounded-full border border-white/10"
        aria-hidden="true"
      ></div>
      <h2 class="relative text-3xl font-bold tracking-tight md:text-4xl">Ready to speak a new language?</h2>
      <p class="relative mx-auto mt-4 max-w-lg text-kabut">
        Free and open source. Get the latest installer from GitHub.
      </p>
      <div class="relative mt-10 flex flex-wrap justify-center gap-4">
        <a
          href="https://github.com/ose-id/lingua/releases"
          class="tombol inline-flex items-center gap-2 rounded-xl bg-white px-6 py-3 font-semibold text-arang hover:-translate-y-0.5"
        >
          <AppIcon name="download" class="h-5 w-5" />
          Download now
        </a>
        <a
          href="https://github.com/ose-id/lingua"
          class="tombol inline-flex items-center gap-2 rounded-xl border border-white/15 px-6 py-3 font-semibold hover:bg-white/5"
        >
          <AppIcon name="github" class="h-5 w-5" />
          View on GitHub
        </a>
      </div>
    </div>
  </section>
</template>
