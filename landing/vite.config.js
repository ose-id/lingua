import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import tailwindcss from "@tailwindcss/vite";

// GitHub Pages memakai path /lingua/ (repo ose-id/lingua). Saat dev, dilayani dari /.
export default defineConfig({
  base: process.env.GITHUB_ACTIONS ? "/lingua/" : "/",
  plugins: [vue(), tailwindcss()],
});
