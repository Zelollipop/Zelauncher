import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";

// Everything is bundled locally: no CDN, no remote fonts, no runtime network access.
export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  server: { port: 5173, strictPort: true, host: "localhost" },
  build: {
    target: "es2022",
    sourcemap: false,
    // Inline nothing as data: URLs except tiny images, and keep CSS in files (CSP: style-src 'self').
    assetsInlineLimit: 0,
    cssCodeSplit: false,
  },
});
