// Builds the in-browser demo of Peak into build-demo/, served by the website
// at /demo/. Same interface, made-up data, and a "download Peak" prompt for
// anything that needs the real app.
import { spawnSync } from 'node:child_process';

const r = spawnSync('npx', ['vite', 'build'], {
  stdio: 'inherit',
  shell: process.platform === 'win32',
  env: { ...process.env, VITE_PEAK_DEMO: '1' }
});
process.exit(r.status ?? 1);
