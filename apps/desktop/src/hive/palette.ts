// Anthro² palette: Claude-app warm darks, Claude-orange animal bots, teal = verification.
// Surfaces and text are re-read from the DOM theme (styles.css variables) by `syncPalette()`
// before the scene is built, so the Hive follows dark/light/accent settings.
export const C = {
  // Surfaces/text: the Claude desktop app's warm dark neutrals (keep in sync with styles.css).
  ink: 0x1f1e1d,
  floorA: 0x21201f,
  floorB: 0x252423,
  wall: 0x2a2927,
  wallTrim: 0x3b3a37,
  panel: 0x1a1918,
  line: 0x3b3a37,
  cream: 0xf0eee6,
  dim: 0x9c9a92,
  coral: 0xd97757,
  coralHi: 0xe8957a,
  coralLo: 0xa8553b,
  teal: 0x3fa7a0,
  tealHi: 0x76d3c6,
  tealLo: 0x23706b,
  amber: 0xd97757,
  gold: 0xf7d154,
  green: 0x7cc46a,
  red: 0xe0645a,
  screen: 0x141413,
  wood: 0x5e4636,
  woodHi: 0x7a5b45,
  pit: 0x0d0d0c,
  /** Agent sprites (lib/animals.ts), read from the --sprite-* variables. */
  spriteBody: 0xd77757,
  spriteShade: 0xa8553b,
  spriteLight: 0xf0eee6,
  spriteDark: 0x1f1e1d,
  spriteGold: 0xf7d154,
};

const hex = (css: CSSStyleDeclaration, name: string, fallback: number) => {
  const v = css.getPropertyValue(name).trim();
  return /^#[0-9a-f]{6}$/i.test(v) ? parseInt(v.slice(1), 16) : fallback;
};
/** Mix two 0xRRGGBB colors, t in 0..1 toward b. */
const mix = (a: number, b: number, t: number) => {
  const ch = (s: number) => Math.round(((a >> s) & 255) * (1 - t) + ((b >> s) & 255) * t) << s;
  return ch(16) | ch(8) | ch(0);
};

/** Pull the current theme from CSS variables into `C` (call before building textures). */
export function syncPalette() {
  if (typeof document === "undefined") return;
  const css = getComputedStyle(document.documentElement);
  C.ink = hex(css, "--ink", C.ink);
  C.panel = hex(css, "--panel", C.panel);
  C.wall = hex(css, "--panel-2", C.wall);
  C.line = hex(css, "--line", C.line);
  C.wallTrim = C.line;
  C.cream = hex(css, "--cream", C.cream);
  C.dim = hex(css, "--dim", C.dim);
  C.teal = hex(css, "--teal", C.teal);
  C.tealHi = hex(css, "--teal-hi", C.tealHi);
  C.gold = hex(css, "--gold", C.gold);
  C.green = hex(css, "--green", C.green);
  C.red = hex(css, "--red", C.red);
  C.spriteBody = hex(css, "--sprite-body", C.spriteBody);
  C.spriteShade = hex(css, "--sprite-shade", C.spriteShade);
  C.spriteLight = hex(css, "--sprite-light", C.spriteLight);
  C.spriteDark = hex(css, "--sprite-dark", C.spriteDark);
  C.spriteGold = hex(css, "--sprite-gold", C.spriteGold);
  C.floorA = mix(C.ink, C.cream, 0.01);
  C.floorB = mix(C.ink, C.cream, 0.035);
  // Recessed areas: darker than the floor on a dark theme, a light grey on a light one.
  const light = ((C.ink >> 16) & 255) > 128;
  C.screen = light ? mix(C.ink, C.cream, 0.08) : mix(C.ink, 0x000000, 0.35);
  C.pit = light ? mix(C.ink, C.cream, 0.12) : 0x0d0d0c;
}
