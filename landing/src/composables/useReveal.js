import { onMounted, onUnmounted } from "vue";

// Animasi saat elemen .muncul atau .garis-langkah terlihat di layar. Sekali muncul, tidak disembunyikan lagi.
export function useReveal(rootRef) {
  let pengamat = null;

  onMounted(() => {
    const root = rootRef?.value ?? document;
    pengamat = new IntersectionObserver(
      (entri) => {
        for (const e of entri) {
          if (e.isIntersecting) {
            e.target.classList.add("terlihat");
            pengamat.unobserve(e.target);
          }
        }
      },
      { threshold: 0.15, rootMargin: "0px 0px -8% 0px" },
    );

    root.querySelectorAll(".muncul, .garis-langkah").forEach((el) => pengamat.observe(el));
  });

  onUnmounted(() => {
    pengamat?.disconnect();
  });
}
