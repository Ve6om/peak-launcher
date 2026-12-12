// Tauri doesn't have a Node.js server to do proper SSR
// so we use adapter-static with a fallback to index.html to put the site in SPA mode
// See: https://svelte.dev/docs/kit/single-page-apps
// See: https://v2.tauri.app/start/frontend/sveltekit/ for more info
import adapter from "@sveltejs/adapter-static";
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";

// `npm run build:demo` builds the in-browser demo for peaklauncher.com/demo/.
const demo = process.env.VITE_PEAK_DEMO === "1";

/** @type {import('@sveltejs/kit').Config} */
const config = {
  preprocess: vitePreprocess(),
  kit: {
    adapter: adapter({
      pages: demo ? "build-demo" : "build",
      assets: demo ? "build-demo" : "build",
      fallback: "index.html",
    }),
    paths: { base: demo ? "/demo" : "" },
  },
};

export default config;
