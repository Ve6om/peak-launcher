// Screen-sized copies of modpack banners (see banners.rs). Their paths are
// remembered between runs so banners show straight away; each one is checked
// once a run in case the cache was cleared.
import { api, isTauri } from './api';

const KEY = 'peak.bannerPreviews';
let toUrl: ((path: string) => string) | null = null;

function remembered(): Record<string, string> {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? '{}');
  } catch {
    return {};
  }
}

const paths = $state<Record<string, string>>(isTauri ? remembered() : {});
/** Bumped when a cached copy had to be made again, so the page reloads it. */
const versions = $state<Record<string, number>>({});
const failed = $state<Record<string, true>>({});
const checked = new Set<string>();

if (isTauri) {
  import('@tauri-apps/api/core').then((m) => (toUrl = m.convertFileSrc)).catch(() => {});
}

function save() {
  try {
    // Keep the newest 200.
    const entries = Object.entries(paths).slice(-200);
    localStorage.setItem(KEY, JSON.stringify(Object.fromEntries(entries)));
  } catch {
    // Storage full or blocked: they're made again next run.
  }
}

function check(url: string) {
  if (checked.has(url)) return;
  checked.add(url);
  api
    .bannerPreview(url)
    .then(([path, fresh]) => {
      const had = paths[url];
      paths[url] = path;
      if (had && fresh) versions[url] = (versions[url] ?? 0) + 1;
      if (had !== path) save();
    })
    .catch(() => (failed[url] = true));
}

/**
 * The banner to show for a web picture: its small copy when there is one,
 * nothing while it's first being made, and the original if it can't be made.
 */
export function bannerPreview(url: string | null | undefined): string | null {
  if (!url) return null;
  if (!isTauri || !toUrl || !/^https?:/.test(url) || failed[url]) return url;
  check(url);
  const path = paths[url];
  if (!path) return null;
  const v = versions[url];
  return toUrl(path) + (v ? `?v=${v}` : '');
}
