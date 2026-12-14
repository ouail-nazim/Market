// Shop branding: name, default language, base colour and logo. The colour gives the whole --md-* token set,
// light and dark, as Material 3 tonal palettes: a tone is a CIELAB lightness, so text on a tone 40 colour
// and on a tone 90 container stays readable whatever the hue.
import { createContext, useContext } from "react";
import type { Lang } from "./i18n";

export interface Branding {
  name: string;
  language: Lang;
  color: string;
  logo: string | null;
}

export const DEFAULT_COLOR = "#006d3b";
export const DEFAULT_NAME = "Supermarché";
export const DEFAULT_BRANDING: Branding = { name: DEFAULT_NAME, language: "fr", color: DEFAULT_COLOR, logo: null };

export const PRESETS: { id: string; color: string }[] = [
  { id: "green", color: DEFAULT_COLOR },
  { id: "teal", color: "#00696e" },
  { id: "blue", color: "#1b5fb4" },
  { id: "indigo", color: "#4a4fb0" },
  { id: "purple", color: "#7b3f9e" },
  { id: "red", color: "#b3261e" },
  { id: "orange", color: "#b25000" },
  { id: "brown", color: "#7a5a3a" },
];

// ---------- colour maths: sRGB <-> CIELAB (D65) ----------

type Lab = [number, number, number];
const WHITE = [0.95047, 1, 1.08883];

const toLinear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const fromLinear = (c: number) => (c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055);
const f = (t: number) => (t > 216 / 24389 ? Math.cbrt(t) : (24389 / 27 * t + 16) / 116);
const fInv = (t: number) => (t ** 3 > 216 / 24389 ? t ** 3 : (116 * t - 16) / (24389 / 27));

export function hexToRgb(hex: string): [number, number, number] {
  const n = parseInt(hex.replace("#", ""), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function rgbToLab([r, g, b]: [number, number, number]): Lab {
  const [lr, lg, lb] = [r, g, b].map((c) => toLinear(c / 255));
  const x = (0.4124564 * lr + 0.3575761 * lg + 0.1804375 * lb) / WHITE[0];
  const y = 0.2126729 * lr + 0.7151522 * lg + 0.072175 * lb;
  const z = (0.0193339 * lr + 0.119192 * lg + 0.9503041 * lb) / WHITE[2];
  const [fx, fy, fz] = [f(x), f(y), f(z)];
  return [116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)];
}

// Linear sRGB of a Lab colour, or null when it is outside the screen gamut.
function labToLinear([l, a, b]: Lab): [number, number, number] | null {
  const fy = (l + 16) / 116;
  const x = fInv(fy + a / 500) * WHITE[0];
  const y = fInv(fy);
  const z = fInv(fy - b / 200) * WHITE[2];
  const rgb: [number, number, number] = [
    3.2404542 * x - 1.5371385 * y - 0.4985314 * z,
    -0.969266 * x + 1.8760108 * y + 0.041556 * z,
    0.0556434 * x - 0.2040259 * y + 1.0572252 * z,
  ];
  return rgb.every((c) => c >= -0.0001 && c <= 1.0001) ? rgb : null;
}

const hex2 = (c: number) => Math.round(Math.min(1, Math.max(0, fromLinear(c))) * 255).toString(16).padStart(2, "0");

// The colour of this lightness (tone 0-100) and hue, with the most chroma up to `chroma` that the screen shows.
function tone(t: number, hue: number, chroma: number): string {
  const lab = (c: number): Lab => [t, c * Math.cos(hue), c * Math.sin(hue)];
  let [lo, hi] = [0, chroma];
  if (!labToLinear(lab(hi))) {
    for (let i = 0; i < 18; i++) {
      const mid = (lo + hi) / 2;
      if (labToLinear(lab(mid))) lo = mid;
      else hi = mid;
    }
    hi = lo;
  }
  const rgb = labToLinear(lab(hi)) ?? labToLinear([t, 0, 0])!;
  return "#" + rgb.map(hex2).join("");
}

function rgba(hex: string, alpha: number) {
  const [r, g, b] = hexToRgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

export function isHex(c: string) {
  return /^#[0-9a-fA-F]{6}$/.test(c);
}

// ---------- tokens ----------

export function themeTokens(seed: string): { light: Record<string, string>; dark: Record<string, string> } {
  const [, a, b] = rgbToLab(hexToRgb(isHex(seed) ? seed : DEFAULT_COLOR));
  const hue = Math.atan2(b, a);
  const c = Math.hypot(a, b);
  const grey = c < 8;
  const p = (t: number) => tone(t, hue, grey ? c : Math.max(c, 48));
  const s = (t: number) => tone(t, hue, grey ? c / 2 : 16);
  const tt = (t: number) => tone(t, hue + Math.PI / 3, grey ? c / 2 : 28);
  const n = (t: number) => tone(t, hue, 3);
  const nv = (t: number) => tone(t, hue, 7);

  const light: Record<string, string> = {
    "--md-primary": p(40),
    "--md-on-primary": "#ffffff",
    "--md-primary-container": p(90),
    "--md-on-primary-container": p(10),
    "--md-secondary-container": s(90),
    "--md-on-secondary-container": s(10),
    "--md-tertiary": tt(40),
    "--md-tertiary-container": tt(90),
    "--md-on-tertiary-container": tt(10),
    "--md-surface": n(98),
    "--md-surface-lowest": "#ffffff",
    "--md-surface-low": n(96),
    "--md-surface-container": n(94),
    "--md-surface-high": n(92),
    "--md-surface-highest": n(90),
    "--md-on-surface": n(10),
    "--md-on-surface-variant": nv(30),
    "--md-outline": nv(50),
    "--md-outline-variant": nv(80),
    "--md-error": "#ba1a1a",
    "--md-error-container": "#ffdad6",
    "--md-on-error-container": "#410002",
    "--md-warning": "#8a5300",
    "--md-warning-container": "#ffddb5",
    "--md-scrim": rgba(n(5), 0.38),
    "--glass": "rgba(255, 255, 255, 0.66)",
    "--glass-strong": "rgba(255, 255, 255, 0.88)",
    "--glass-border": "rgba(255, 255, 255, 0.7)",
    "--brand-gradient": `linear-gradient(135deg, ${p(48)}, ${tt(36)})`,
    "--bg-wash": [
      `radial-gradient(1200px 600px at -10% -20%, ${rgba(p(40), 0.13)}, transparent 60%)`,
      `radial-gradient(900px 500px at 110% -10%, ${rgba(tt(40), 0.12)}, transparent 60%)`,
      `radial-gradient(900px 700px at 50% 120%, ${rgba(p(40), 0.07)}, transparent 60%)`,
    ].join(", "),
  };
  const dark: Record<string, string> = {
    "--md-primary": p(80),
    "--md-on-primary": p(20),
    "--md-primary-container": p(30),
    "--md-on-primary-container": p(90),
    "--md-secondary-container": s(30),
    "--md-on-secondary-container": s(90),
    "--md-tertiary": tt(80),
    "--md-tertiary-container": tt(30),
    "--md-on-tertiary-container": tt(90),
    "--md-surface": n(6),
    "--md-surface-lowest": n(10),
    "--md-surface-low": n(12),
    "--md-surface-container": n(14),
    "--md-surface-high": n(18),
    "--md-surface-highest": n(23),
    "--md-on-surface": n(90),
    "--md-on-surface-variant": nv(80),
    "--md-outline": nv(60),
    "--md-outline-variant": nv(27),
    "--md-error": "#ffb4ab",
    "--md-error-container": "#93000a",
    "--md-on-error-container": "#ffdad6",
    "--md-warning": "#ffb95c",
    "--md-warning-container": "#5c3a00",
    "--md-scrim": "rgba(0, 0, 0, 0.55)",
    "--glass-border": "rgba(255, 255, 255, 0.07)",
    "--glass": rgba(n(10), 0.66),
    "--glass-strong": rgba(n(13), 0.9),
    "--brand-gradient": `linear-gradient(135deg, ${p(42)}, ${tt(32)})`,
    "--bg-wash": [
      `radial-gradient(1200px 600px at -10% -20%, ${rgba(p(80), 0.09)}, transparent 60%)`,
      `radial-gradient(900px 500px at 110% -10%, ${rgba(tt(80), 0.08)}, transparent 60%)`,
    ].join(", "),
  };
  return { light, dark };
}

const block = (selector: string, tokens: Record<string, string>) =>
  `${selector} {\n${Object.entries(tokens).map(([k, v]) => `  ${k}: ${v};`).join("\n")}\n}`;

// The default green keeps the hand-tuned values of App.css; any other colour overrides them.
// "html:root" wins over the ":root" rules of App.css whatever the order of the style sheets.
export function applyTheme(seed: string) {
  let el = document.getElementById("shop-theme") as HTMLStyleElement | null;
  if (!el) {
    el = document.createElement("style");
    el.id = "shop-theme";
    document.head.appendChild(el);
  }
  const color = seed.toLowerCase();
  if (!isHex(color) || color === DEFAULT_COLOR) {
    el.textContent = "";
    return;
  }
  const { light, dark } = themeTokens(color);
  el.textContent = `${block("html:root", light)}\n${block('html:root[data-theme="dark"]', dark)}`;
}

export function applyBranding(b: Branding) {
  applyTheme(b.color);
  document.title = b.name || DEFAULT_NAME;
}

const CACHE = "branding";

// The last branding seen, so the colours and the name show at once, before the server answers.
export function cachedBranding(): Branding {
  try {
    const b = JSON.parse(localStorage.getItem(CACHE) ?? "null");
    if (b && typeof b.name === "string" && isHex(b.color)) return { ...DEFAULT_BRANDING, ...b };
  } catch {
    // A broken cache is ignored.
  }
  return DEFAULT_BRANDING;
}

export function cacheBranding(b: Branding) {
  try {
    localStorage.setItem(CACHE, JSON.stringify(b));
  } catch {
    // Quota full (big logo): the app still works, only the first paint uses the defaults.
  }
}

export interface BrandingState {
  // What the screen shows: the preview while one is set, else the saved branding.
  branding: Branding;
  stored: Branding;
  // Shows a branding everywhere without saving it (null goes back to the saved one).
  preview: (b: Branding | null) => void;
  // Called after a save: becomes the saved branding.
  saved: (b: Branding) => void;
}

export const BrandingContext = createContext<BrandingState>({
  branding: DEFAULT_BRANDING,
  stored: DEFAULT_BRANDING,
  preview: () => {},
  saved: () => {},
});

export function useBranding() {
  return useContext(BrandingContext);
}

// Image picked from a file: drawn on a canvas at most `size` px, kept as a small data URL
// (PNG keeps a logo's transparency, JPEG keeps a photo light).
export function resizeImage(file: File, size = 160, type: "image/png" | "image/jpeg" = "image/png"): Promise<string> {
  return new Promise((resolve, reject) => {
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
      const scale = Math.min(1, size / Math.max(img.width, img.height));
      const canvas = document.createElement("canvas");
      canvas.width = Math.max(1, Math.round(img.width * scale));
      canvas.height = Math.max(1, Math.round(img.height * scale));
      URL.revokeObjectURL(url);
      const ctx = canvas.getContext("2d")!;
      if (type === "image/jpeg") {
        ctx.fillStyle = "#ffffff";
        ctx.fillRect(0, 0, canvas.width, canvas.height);
      }
      ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
      resolve(canvas.toDataURL(type, 0.85));
    };
    img.onerror = () => {
      URL.revokeObjectURL(url);
      reject("bad_image");
    };
    img.src = url;
  });
}
