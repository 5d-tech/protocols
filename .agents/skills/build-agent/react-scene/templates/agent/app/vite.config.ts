// Builds the scene for the scene sandbox: relative URLs, no sourcemaps, no
// `crossorigin` (the scene's origin is opaque, so it would turn same-bundle
// scripts into CORS requests), and every asset shipped with the scene.
//
// Mode "single" (change SCENE_MODE to switch):
//   single → ../scene/index.html, one self-contained file; install with show_scene path "scene"
//   dir    → ../scene/dist/, a folder; install with show_scene path "scene/dist"
// Keep the show_scene call in SYSTEM.md in step with this.
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";
import { viteSingleFile } from "vite-plugin-singlefile";

const SCENE_MODE: "single" | "dir" = "single";

const noCrossorigin = (): Plugin => ({
  name: "scene-no-crossorigin",
  transformIndexHtml: (html) => html.replace(/\s+crossorigin(="[^"]*")?/g, ""),
});

export default defineConfig({
  base: "./",
  publicDir: false,
  plugins: [
    react(),
    noCrossorigin(),
    ...(SCENE_MODE === "single" ? [viteSingleFile()] : []),
  ],
  build: {
    outDir: SCENE_MODE === "single" ? "../scene" : "../scene/dist",
    emptyOutDir: true,
    sourcemap: false,
    modulePreload: false,
    assetsInlineLimit: SCENE_MODE === "single" ? 100_000_000 : 0,
  },
});
