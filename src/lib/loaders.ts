// Mod loader logos and colours, shared by every place that shows them.
import { base } from '$app/paths';

export const LOADER_ICONS: Record<string, string> = {
  vanilla: `${base}/loaders/vanilla.svg`,
  fabric: `${base}/loaders/fabric.png`,
  quilt: `${base}/loaders/quilt.png`,
  neoforge: `${base}/loaders/neoforge.png`,
  forge: `${base}/loaders/forge.png`
};

/** Pixel-art logos, drawn sharp instead of blurred when scaled. */
export const PIXEL_ART = new Set(['fabric', 'quilt', 'neoforge']);

/** Each loader's brand colour, used for the glow behind its logo. */
export const LOADER_TINTS: Record<string, string> = {
  vanilla: '#5fa83c',
  fabric: '#dbd0b4',
  quilt: '#9c4bf5',
  neoforge: '#e07a2b',
  forge: '#dfa86a'
};

export const loaderIcon = (loader: string) => LOADER_ICONS[loader] ?? LOADER_ICONS.vanilla;
export const loaderTint = (loader: string) => LOADER_TINTS[loader] ?? LOADER_TINTS.vanilla;
