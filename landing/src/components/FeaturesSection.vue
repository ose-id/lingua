<script setup>
import AppIcon from "./AppIcon.vue";

const features = [
  {
    icon: "mic",
    title: "Local wake word",
    description:
      "Wake word detection runs on your computer. Audio is sent to Gemini only after you call the assistant.",
    delay: "0ms",
  },
  {
    icon: "highlight",
    title: "Word highlighting",
    description: "Each word the AI speaks is highlighted, so you can follow along while you listen.",
    delay: "120ms",
  },
  {
    icon: "languages",
    title: "Translations",
    description:
      "A translation into the language you understand appears below each reply. Pick it from the avatar menu.",
    delay: "240ms",
  },
  {
    icon: "stop",
    title: "Ends naturally",
    description:
      'Say "stop", "goodbye", or "that\'s all for today", and the AI says goodbye before the conversation closes.',
    delay: "120ms",
  },
  {
    icon: "target",
    title: "Conversation only",
    description:
      "The tutor focuses on conversation. Requests outside that, such as writing code, are politely declined.",
    delay: "240ms",
  },
  {
    icon: "float",
    title: "Floating avatar",
    description:
      "A small avatar stays on screen without covering your work. Click it for the menu, settings, and daily token usage.",
    delay: "360ms",
  },
];
</script>

<template>
  <section id="features" class="mx-auto max-w-6xl px-6 py-24">
    <div class="muncul mb-14 max-w-2xl">
      <h2 class="text-3xl font-bold tracking-tight md:text-4xl">
        Built for practice, not just questions and answers.
      </h2>
      <p class="mt-4 text-kabut">
        Everything you need to speak with confidence, and nothing that gets in the way.
      </p>
    </div>

    <div class="grid gap-5 md:grid-cols-2 lg:grid-cols-3">
      <div
        v-for="feature in features"
        :key="feature.title"
        class="muncul h-full"
        :style="{ '--tunda': feature.delay }"
      >
        <article
          class="tombol h-full rounded-2xl border border-lidah/15 bg-lidah/[0.04] p-7 hover:-translate-y-1 hover:border-jingga/60 hover:bg-lidah/[0.08]"
        >
          <div class="mb-5 flex h-11 w-11 items-center justify-center rounded-xl bg-jingga text-mulut-dalam">
            <AppIcon :name="feature.icon" class="h-5 w-5" />
          </div>
          <h3 class="mb-2 text-lg font-semibold">{{ feature.title }}</h3>
          <p class="text-sm leading-relaxed text-kabut">{{ feature.description }}</p>
        </article>
      </div>
    </div>
  </section>
</template>
