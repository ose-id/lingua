import { createApp } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";

// Dua jendela memuat halaman yang sama; komponennya dipilih dari label jendela.
// Diimpor dinamis supaya CSS satu jendela tidak ikut terpasang di jendela lain.
const halaman = {
  melayang: () => import("./Melayang.vue"),
  pengaturan: () => import("./Pengaturan.vue"),
};
const label = getCurrentWindow().label;
if (label !== "melayang") document.documentElement.style.background = "var(--latar)";
const muat = halaman[label] ?? halaman.pengaturan;
muat().then((m) => createApp(m.default).mount("#app"));
