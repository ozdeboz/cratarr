// A cover's accent (decision 0021): its most vivid hue, its lightness moved until it reads against the veiled cover. The
// menus take it for any cover (accentOf), and the player for what it shows (lib/playing/remote, accentFrom). In the browser.

/** The accent for any cover (the menus, decision 0021); null for a grey cover or one that does not load. */
export function accentOf(src: string): Promise<string | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.decoding = 'async';
    img.onload = () => {
      try {
        resolve(accentFrom(img));
      } catch {
        resolve(null);
      }
    };
    img.onerror = () => resolve(null);
    img.src = src;
  });
}

function dark() {
  const t = document.documentElement.dataset.theme;
  return t ? t === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches;
}

/** RGB 0..255 to HSL with h in 0..360, s and l in 0..1. */
function hsl(r: number, g: number, b: number): [number, number, number] {
  r /= 255;
  g /= 255;
  b /= 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  const h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, s, l];
}

function rgbOf(h: number, s: number, l: number): [number, number, number] {
  const k = (n: number) => (n + h / 30) % 12;
  const a = s * Math.min(l, 1 - l);
  const f = (n: number) => l - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1)));
  return [f(0) * 255, f(8) * 255, f(4) * 255];
}

function luminance([r, g, b]: [number, number, number]) {
  const c = (v: number) => {
    v /= 255;
    return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * c(r) + 0.7152 * c(g) + 0.0722 * c(b);
}

const contrast = (a: [number, number, number], b: [number, number, number]) => {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
};

/** The cover's most vivid hue (hue buckets weighted by saturation, away from black and white), its lightness moved
 *  until it reads at 5.5:1 against the veiled cover. */
export function accentFrom(img: HTMLImageElement): string | null {
  const N = 40;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = N;
  const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
  ctx.drawImage(img, 0, 0, N, N);
  const px = ctx.getImageData(0, 0, N, N).data;
  const bins = Array.from({ length: 24 }, () => ({ w: 0, r: 0, g: 0, b: 0 }));
  const avg = [0, 0, 0];
  for (let i = 0; i < px.length; i += 4) {
    const [r, g, b] = [px[i], px[i + 1], px[i + 2]];
    avg[0] += r;
    avg[1] += g;
    avg[2] += b;
    const [h, s, l] = hsl(r, g, b);
    const w = s * s * (1 - Math.abs(l - 0.5) * 2);
    const bin = bins[Math.floor(h / 15) % 24];
    bin.w += w;
    bin.r += r * w;
    bin.g += g * w;
    bin.b += b * w;
  }
  const best = bins.reduce((a, b) => (b.w > a.w ? b : a));
  if (best.w < N * N * 0.01) return null; // a grey cover: no colour to take
  const [h, s] = hsl(best.r / best.w, best.g / best.w, best.b / best.w);
  // The background the accent sits on: the cover's average under the veil (black 67.5 %, or white 75 % when light).
  const isDark = dark();
  const veil = isDark ? 0 : 255;
  const share = isDark ? 0.675 : 0.75;
  const n = px.length / 4;
  const surface = avg.map((v) => (v / n) * (1 - share) + veil * share) as [number, number, number];
  const sat = Math.max(0.45, s);
  let l = isDark ? 0.5 : 0.45;
  for (let i = 0; i < 40 && contrast(rgbOf(h, sat, l), surface) < 5.5; i++) l = isDark ? Math.min(0.95, l + 0.02) : Math.max(0.05, l - 0.02);
  const [r, g, b] = rgbOf(h, sat, l).map(Math.round);
  return `rgb(${r} ${g} ${b})`;
}
