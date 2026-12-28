<script setup>
const steps = [
  {
    number: 1,
    title: "Install",
    description: "Download the installer from the Releases page and run it.",
    delay: "0ms",
  },
  {
    number: 2,
    title: "Add your API key",
    description:
      "Create a Gemini API key in Google AI Studio and paste it in Settings. The key is stored on your computer.",
    delay: "150ms",
  },
  {
    number: 3,
    title: "Start talking",
    description: 'Say "HELLO FRIEND" and start speaking. See you in the next conversation.',
    delay: "300ms",
  },
];
</script>

<template>
  <section id="how-it-works" class="mx-auto max-w-6xl px-6 py-24">
    <div class="muncul mb-14 max-w-2xl">
      <h2 class="text-3xl font-bold tracking-tight md:text-4xl">Three steps to get started.</h2>
      <p class="mt-4 text-kabut">Once your API key is set up, the app is ready to use.</p>
    </div>

    <div class="relative">
      <div
        class="garis-langkah absolute left-6 top-0 hidden h-full w-px bg-jingga/50 md:left-0 md:top-6 md:block md:h-px md:w-full"
        aria-hidden="true"
      ></div>

      <ol class="relative grid gap-10 md:grid-cols-3">
        <li
          v-for="step in steps"
          :key="step.number"
          class="muncul relative"
          :style="{ '--tunda': step.delay }"
        >
          <span class="mb-5 flex h-12 w-12 items-center justify-center rounded-full bg-jingga font-bold text-mulut-dalam">
            {{ step.number }}
          </span>
          <h3 class="mb-2 text-lg font-semibold">{{ step.title }}</h3>
          <p class="text-sm leading-relaxed text-kabut">{{ step.description }}</p>
        </li>
      </ol>
    </div>
  </section>
</template>
