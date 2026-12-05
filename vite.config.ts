/** Configures the Vue build and local Tauri development server. */
import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import tailwindcss from "@tailwindcss/vite";
import vueDevTools from "vite-plugin-vue-devtools";
// @ts-expect-error type error without @types/node package
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(({ command, isPreview }) => ({
  // Attach the inspector to the workspace, away from transparent desktop overlays.
  plugins: [vue(), tailwindcss(), command === "serve" && !isPreview && vueDevTools({ appendTo: "/src/routes/index.ts" })],

  // Give the editor engine its own chunk while it remains a dependency of the editor route.
  build: {
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [{ name: "prosemirror", test: /node_modules[\\/]prosemirror-/ }],
        },
      },
    },
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
