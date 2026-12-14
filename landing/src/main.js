import "./style.css";

// Animasi saat elemen .muncul terlihat di layar. Sekali muncul, tidak disembunyikan lagi.
const pengamat = new IntersectionObserver(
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
document.querySelectorAll(".muncul, .garis-langkah").forEach((el) => pengamat.observe(el));

// Tahun di footer.
document.getElementById("tahun").textContent = new Date().getFullYear();
