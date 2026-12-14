<script setup>
import { ref } from "vue";
import { useReveal } from "./composables/useReveal.js";
import SiteHeader from "./components/SiteHeader.vue";
import HeroSection from "./components/HeroSection.vue";
import FeaturesSection from "./components/FeaturesSection.vue";
import HowItWorksSection from "./components/HowItWorksSection.vue";
import CtaSection from "./components/CtaSection.vue";
import SiteFooter from "./components/SiteFooter.vue";

const pageRef = ref(null);
useReveal(pageRef);
</script>

<template>
  <div ref="pageRef">
    <div class="cahaya pointer-events-none fixed inset-0 -z-10"></div>

    <SiteHeader />

    <main>
      <HeroSection />
      <FeaturesSection />
      <HowItWorksSection />
      <CtaSection />
    </main>

    <SiteFooter />
  </div>
</template>
