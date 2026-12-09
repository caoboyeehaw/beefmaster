import { readFileSync } from "node:fs";
import { defineConfig } from "vite";
import solid from "vite-plugin-solid";

// `pnpm preview` serves the build with the same CSP as the Tauri window, so browser
// screenshots catch CSP breakage (e.g. Pixi needing eval) before the desktop build does.
const csp: string = JSON.parse(readFileSync(new URL("./src-tauri/tauri.conf.json", import.meta.url), "utf8")).app.security.csp;

// Tauri expects a fixed dev port and no screen clearing.
export default defineConfig({
  plugins: [solid()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  preview: { port: 1420, strictPort: true, headers: { "Content-Security-Policy": csp } },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: { target: "es2022", sourcemap: false },
});
