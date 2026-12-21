import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import tailwindcss from "@tailwindcss/vite";

// Situs memakai custom domain lingua.ose.web.id, jadi dilayani dari root /.
export default defineConfig({
  base: "/",
  plugins: [vue(), tailwindcss()],
});
