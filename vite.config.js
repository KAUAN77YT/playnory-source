import { defineConfig } from "vite";

export default defineConfig({
  base: "./",

  server: {
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
});