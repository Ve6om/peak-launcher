// Made-up Minecraft skins for the preview and the website demo, painted
// pixel by pixel with some shading so they look like skins people actually
// wear. All original characters; nothing here is a real player's skin.

type Rgb = [number, number, number];

interface Look {
  skin: string;
  hair: string;
  eyes: string;
  top: string;
  /** Second colour on the top: hoodie strings, flannel stripes, jacket lining. */
  accent: string;
  pants: string;
  shoes: string;
  style: 'hoodie' | 'tee' | 'flannel' | 'jacket' | 'sweater';
  longHair?: boolean;
  cap?: string;
}

const LOOKS: Look[] = [
  { skin: '#e0ac86', hair: '#5a3a24', eyes: '#3f7bd1', top: '#2f8f8b', accent: '#e9ecef', pants: '#2c3a57', shoes: '#eeeeee', style: 'hoodie' },
  { skin: '#f1c7a5', hair: '#b4471f', eyes: '#3f8f4a', top: '#3d5a3a', accent: '#f4f1ea', pants: '#6b4a32', shoes: '#4a3424', style: 'jacket' },
  { skin: '#8d5a3c', hair: '#1d1a18', eyes: '#4a3020', top: '#e08a2b', accent: '#ffffff', pants: '#5d6068', shoes: '#2b2b2b', style: 'tee', cap: '#2b2f3a' },
  { skin: '#f3cfb3', hair: '#e5c56a', eyes: '#4d7fb8', top: '#7d58b8', accent: '#c8b4ea', pants: '#26262c', shoes: '#7a4b2d', style: 'sweater', longHair: true },
  { skin: '#c68f66', hair: '#262020', eyes: '#3a2a1e', top: '#b23a32', accent: '#2a2a2a', pants: '#3a5d8f', shoes: '#6a4a30', style: 'flannel' },
  { skin: '#a8714d', hair: '#3a2418', eyes: '#2f5a3a', top: '#2c3e63', accent: '#d9b34a', pants: '#40362e', shoes: '#1f1f1f', style: 'hoodie', longHair: true }
];

function rgb(hex: string): Rgb {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/** Same skin every time for the same key. */
function seeded(seed: number) {
  let s = seed >>> 0 || 1;
  return () => ((s = (s * 1664525 + 1013904223) >>> 0) / 4294967296);
}

function hash(text: string) {
  let h = 2166136261;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619);
  return h >>> 0;
}

// Where each part of the body sits on a 64x64 skin: x, y, width, depth, height.
const HEAD = [0, 0, 8, 8, 8];
const BODY = [16, 16, 8, 4, 12];
const RIGHT_ARM = [40, 16, 4, 4, 12];
const LEFT_ARM = [32, 48, 4, 4, 12];
const RIGHT_LEG = [0, 16, 4, 4, 12];
const LEFT_LEG = [16, 48, 4, 4, 12];
const HAT = [32, 0, 8, 8, 8];

type Face = 'top' | 'bottom' | 'right' | 'front' | 'left' | 'back';
/** Colour for one pixel of a face: column, row, face width and height. */
type Paint = (face: Face, x: number, y: number, w: number, h: number) => string | null;

export function paintSkin(key = ''): string {
  const look = key ? LOOKS[hash(key) % LOOKS.length] : LOOKS[0];
  const rand = seeded(hash(key || 'peak'));
  const c = document.createElement('canvas');
  c.width = c.height = 64;
  const g = c.getContext('2d')!;
  const img = g.createImageData(64, 64);

  // Light from above: lower rows a little darker, plus a touch of grain.
  function put(px: number, py: number, hex: string, row: number, rows: number, face: Face) {
    const [r, gr, b] = rgb(hex);
    let k = 1 - (row / Math.max(rows - 1, 1)) * 0.14 + (rand() - 0.5) * 0.07;
    if (face === 'bottom') k *= 0.8;
    if (face === 'back') k *= 0.94;
    const i = (py * 64 + px) * 4;
    img.data[i] = Math.max(0, Math.min(255, r * k));
    img.data[i + 1] = Math.max(0, Math.min(255, gr * k));
    img.data[i + 2] = Math.max(0, Math.min(255, b * k));
    img.data[i + 3] = 255;
  }

  function cuboid([ox, oy, w, d, h]: number[], paint: Paint) {
    const faces: [Face, number, number, number, number][] = [
      ['top', ox + d, oy, w, d],
      ['bottom', ox + d + w, oy, w, d],
      ['right', ox, oy + d, d, h],
      ['front', ox + d, oy + d, w, h],
      ['left', ox + d + w, oy + d, d, h],
      ['back', ox + d * 2 + w, oy + d, w, h]
    ];
    for (const [face, fx, fy, fw, fh] of faces) {
      for (let y = 0; y < fh; y++) {
        for (let x = 0; x < fw; x++) {
          const col = paint(face, x, y, fw, fh);
          if (col) put(fx + x, fy + y, col, y, fh, face);
        }
      }
    }
  }

  const dark = (hex: string, k = 0.7) => {
    const [r, gr, b] = rgb(hex);
    return '#' + [r, gr, b].map((v) => Math.round(v * k).toString(16).padStart(2, '0')).join('');
  };

  // Head: hair on top and back, a fringe, eyebrows, eyes, nose and mouth.
  cuboid(HEAD, (face, x, y) => {
    if (face === 'top') return look.hair;
    if (face === 'bottom') return look.skin;
    const fringe = y === 0 || (y === 1 && x !== 3 && x !== 4 ? true : y === 1);
    if (face === 'back') return y < (look.longHair ? 8 : 6) ? look.hair : look.skin;
    if (face === 'right' || face === 'left') {
      const nearBack = face === 'right' ? x < 4 : x > 3;
      if (y < 2 || (nearBack && y < (look.longHair ? 8 : 5))) return look.hair;
      return look.skin;
    }
    // front
    if (fringe) return look.hair;
    if (y === 2 && (x === 0 || x === 7 || (look.longHair && (x === 1 || x === 6)))) return look.hair;
    if (look.longHair && (x === 0 || x === 7) && y < 7) return look.hair;
    if (y === 3 && (x === 1 || x === 2 || x === 5 || x === 6)) return dark(look.hair, 0.8);
    if (y === 4) {
      if (x === 1 || x === 6) return '#f4f4f4';
      if (x === 2 || x === 5) return look.eyes;
    }
    if (y === 5 && (x === 3 || x === 4)) return dark(look.skin, 0.88);
    if (y === 6 && (x === 3 || x === 4)) return dark(look.skin, 0.62);
    return look.skin;
  });

  // A cap on the hat layer for anyone who wears one.
  if (look.cap) {
    cuboid(HAT, (face, x, y) => {
      if (face === 'top') return look.cap!;
      if (face === 'bottom') return null;
      if (face === 'front') return y < 2 ? look.cap! : y === 2 ? dark(look.cap!, 0.75) : null;
      return y < 2 ? look.cap! : null;
    });
  }

  const shirt = (face: Face, x: number, y: number, w: number): string => {
    switch (look.style) {
      case 'flannel':
        return (x + (face === 'front' ? 0 : 1)) % 3 === 0 || y % 4 === 1 ? dark(look.top, 0.6) : look.top;
      case 'hoodie':
        if (face === 'front' && y >= 1 && y <= 4 && (x === 2 || x === 5)) return look.accent;
        if (face === 'front' && y >= 6 && y <= 8 && x >= 1 && x <= 6) return dark(look.top, 0.85);
        return look.top;
      case 'jacket':
        if (face === 'front' && (x === 3 || x === 4)) return look.accent;
        if (face === 'front' && (x === 2 || x === 5)) return dark(look.top, 0.8);
        return look.top;
      case 'sweater':
        return y === 2 || y === 3 ? look.accent : look.top;
      default:
        if (face === 'front' && y === 0 && (x === 3 || x === 4)) return look.skin;
        if (face === 'front' && y >= 3 && y <= 5 && x >= 2 && x <= 5) return look.accent;
        return look.top;
    }
  };

  // Body: top down to the belt, then trousers.
  cuboid(BODY, (face, x, y, w) => {
    if (face === 'top') return look.top;
    if (face === 'bottom') return look.pants;
    if (y >= 11) return look.pants;
    if (y === 10) return face === 'front' && (x === 3 || x === 4) ? '#a8a8a8' : '#2a2320';
    return shirt(face, x, y, w);
  });

  // Arms: sleeves (short ones on a tee), then hands.
  const sleeve = look.style === 'tee' ? 4 : 10;
  const arm: Paint = (face, x, y) => {
    if (face === 'top') return look.top;
    if (face === 'bottom') return look.skin;
    if (y < sleeve) return look.style === 'flannel' && y % 4 === 1 ? dark(look.top, 0.6) : look.style === 'sweater' && (y === 2 || y === 3) ? look.accent : look.top;
    if (y === sleeve && look.style !== 'tee') return dark(look.top, 0.8);
    return look.skin;
  };
  cuboid(RIGHT_ARM, arm);
  cuboid(LEFT_ARM, arm);

  // Legs: trousers with a seam, then shoes.
  const leg: Paint = (face, x, y) => {
    if (face === 'top') return look.pants;
    if (face === 'bottom') return dark(look.shoes, 0.6);
    if (y >= 10) return y === 11 ? dark(look.shoes, 0.75) : look.shoes;
    if (face === 'front' && y === 5 && rand() < 0.4) return dark(look.pants, 0.85);
    return look.pants;
  };
  cuboid(RIGHT_LEG, leg);
  cuboid(LEFT_LEG, leg);

  g.putImageData(img, 0, 0);
  return c.toDataURL('image/png');
}

/** A made-up cape (64x32 cape texture) so the cape picker has something to show. */
export function paintCape(): string {
  const c = document.createElement('canvas');
  c.width = 64;
  c.height = 32;
  const g = c.getContext('2d')!;
  const rand = seeded(7);
  const px = (x: number, y: number, hex: string) => {
    const [r, gr, b] = rgb(hex);
    const k = 1 + (rand() - 0.5) * 0.08;
    g.fillStyle = `rgb(${r * k},${gr * k},${b * k})`;
    g.fillRect(x, y, 1, 1);
  };
  // Back panel (seen from behind), front panel, edges, top and bottom.
  const panel = (ox: number, oy: number, mark: boolean) => {
    for (let y = 0; y < 16; y++) {
      for (let x = 0; x < 10; x++) {
        const edge = x === 0 || x === 9 || y === 0 || y === 15;
        let col = y < 8 ? '#2f9fb8' : '#257f98';
        if (edge) col = '#c9eef5';
        // A simple arrow pointing up, Peak's "onwards" mark.
        if (mark && ((y === 5 && x >= 4 && x <= 5) || (y === 6 && x >= 3 && x <= 6) || (y >= 7 && y <= 10 && x >= 4 && x <= 5))) col = '#eaf7fa';
        px(ox + x, oy + y, col);
      }
    }
  };
  panel(1, 1, false);
  panel(12, 1, true);
  for (let y = 1; y < 17; y++) {
    px(0, y, '#c9eef5');
    px(11, y, '#c9eef5');
  }
  for (let x = 1; x < 11; x++) {
    px(x, 0, '#c9eef5');
    px(x + 10, 0, '#257f98');
  }
  return c.toDataURL('image/png');
}
