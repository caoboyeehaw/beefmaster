// 8-bit animal body templates and the look of each agent (species colors from lib/species.ts,
// overridable per agent). Shared by the Hive (Pixi textures) and the panels (inline SVG).
// 16x16; '.' is transparent.  X body · a shade · l belly · d eyes/nose · g accent · p pattern

import { NEW_TEMPLATES, SPECIES, SPECIES_BY_ID, type Species } from "./species";

export type SpriteKey = "X" | "a" | "l" | "d" | "g" | "p";
export const SPRITE_KEYS: SpriteKey[] = ["X", "a", "l", "d", "g", "p"];
export const SPRITE_VAR: Record<SpriteKey, string> = {
  X: "--sprite-body",
  a: "--sprite-shade",
  l: "--sprite-light",
  d: "--sprite-dark",
  g: "--sprite-gold",
  p: "--sprite-dark",
};
export const SPRITE_SIZE = 16;

export const ANIMALS: Record<string, string[]> = {
  fox: [
    "..X..........X..",
    "..XX........XX..",
    "..XaX......XaX..",
    "..XXXXXXXXXXXX..",
    ".XXXXXXXXXXXXXX.",
    ".XXdXXXXXXXXdXX.",
    ".XXXXXXXXXXXXXX.",
    "..llXXXXXXXXll..",
    "..lllllddlllll..",
    "...llllllllll...",
    "....XXXXXXXX.XX.",
    "...XXXllllXXXXa.",
    "...XXllllllXXa..",
    "...XXllllllXX...",
    "...XX.XXXX.XX...",
    "...dd......dd...",
  ],
  rabbit: [
    "...XX......XX...",
    "...XlX....XlX...",
    "...XlX....XlX...",
    "...XlX....XlX...",
    "...XXXXXXXXXX...",
    "..XXXXXXXXXXXX..",
    "..XXdXXXXXXdXX..",
    "..XXXXXaaXXXXX..",
    "..XXllXXXXllXX..",
    "...XXXXXXXXXX...",
    "..XXXllllllXXX..",
    ".XXXllllllllXXX.",
    ".XXXllllllllXXXl",
    ".XXXXllllllXXXX.",
    "..XXX.XXXX.XXX..",
    "..ll........ll..",
  ],
  octopus: [
    "................",
    ".....XXXXXX.....",
    "...XXXXXXXXXX...",
    "..XXXXXXXXXXXX..",
    "..XXXXXXXXXXXX..",
    ".XXXlldXXlldXXX.",
    ".XXXlddXXlddXXX.",
    ".XXXXXXXXXXXXXX.",
    ".XXXXXaXXaXXXXX.",
    "..XXXXXXXXXXXX..",
    ".XX.XX.XX.XX.XX.",
    ".XX.XX.XX.XX.XX.",
    "XX..XX.XX.XX..XX",
    "X...XX.XX.XX...X",
    ".....X.XX.X.....",
    "................",
  ],
  turtle: [
    "................",
    "................",
    "......XXXX......",
    ".....XdXXdX.....",
    ".....XXXXXX.....",
    "..X..aaaaaa..X..",
    "..XXaallllaaXX..",
    "...aallaallaa...",
    "..aaallaallaaa..",
    "..aallaallaall..",
    "...aallaallaa...",
    "..XXaaaaaaaaXX..",
    "..X..aaaaaa..X..",
    ".......X........",
    "................",
    "................",
  ],
  bear: [
    "................",
    "..XX........XX..",
    ".XaaX......XaaX.",
    ".XXXXXXXXXXXXXX.",
    "..XXXXXXXXXXXX..",
    "..XXdXXXXXXdXX..",
    "..XXXXllllXXXX..",
    "..XXXllddllXXX..",
    "...XXXllllXXX...",
    "....XXXXXXXX....",
    "..XXXXXXXXXXXX..",
    ".XXXXXllllXXXXX.",
    ".XX.XllllllX.XX.",
    "...XXllllllXX...",
    "...XXXX..XXXX...",
    "...dddd..dddd...",
  ],
  owl: [
    "................",
    "..X..........X..",
    "..XX........XX..",
    "..XXXXXXXXXXXX..",
    ".XllllXXXXllllX.",
    ".XlddlXXXXlddlX.",
    ".XlddlXggXlddlX.",
    ".XllllXggXllllX.",
    ".XXXXXXXXXXXXXX.",
    ".XXalalalalalXX.",
    ".XXlalalalalaXX.",
    ".aXllllllllllXa.",
    ".aXXllllllllXXa.",
    "..XXXXXXXXXXXX..",
    "....gg....gg....",
    "................",
  ],
  cat: [
    "................",
    "..X..........X..",
    "..XX........XX..",
    "..XaX......XaX..",
    "..XXXXXXXXXXXX..",
    ".XXXXXXXXXXXXXX.",
    ".XXggXXXXXXggXX.",
    ".XXgdXXXXXXgdXX.",
    "dXXXXXXaaXXXXXXd",
    ".dXXXXXXXXXXXXd.",
    "..XXXXXXXXXXXX..",
    "...XXXllllXXX...",
    "..XXXllllllXXX..",
    "..XXXllllllXXXaa",
    "..XXXllllllXXXa.",
    "...ll.XXXX.ll...",
  ],
  frog: [
    "................",
    "................",
    "..lll......lll..",
    ".lldlX....Xldll.",
    ".lllXXXXXXXXlll.",
    "..XXXXXXXXXXXX..",
    ".XXXXXXXXXXXXXX.",
    ".XXXdddddddXXXX.",
    ".XXXXXXXXXXXXXX.",
    "..XXllllllllXX..",
    ".XXXllllllllXXX.",
    "XXXXllllllllXXXX",
    "aXX.XXXXXXXX.XXa",
    "aa..XX....XX..aa",
    "....aa....aa....",
    "................",
  ],
  penguin: [
    "................",
    ".....XXXXXX.....",
    "....XXXXXXXX....",
    "...XXllXXllXX...",
    "...XldlXXldlX...",
    "...XllllllllX...",
    "...XlllgglllX...",
    "..XXllllllllXX..",
    ".XXXllllllllXXX.",
    "XaXXllllllllXXaX",
    "XaXXllllllllXXaX",
    ".aXXllllllllXXa.",
    "..XXllllllllXX..",
    "...XXllllllXX...",
    "....XXXXXXXX....",
    "...ggg....ggg...",
  ],
  hedgehog: [
    "................",
    "...a.a.a.a.a....",
    "..aaaaaaaaaaaa..",
    ".aaaaaaaaaaaaaa.",
    "aaaaaaaaaaaaaaaa",
    "aaaaXXXXXXXXaaaa",
    "aaaXXdXXXXdXXaaa",
    "aaaXXXXXXXXXXaaa",
    "aaaXXXXddXXXXaaa",
    ".aaaXXllllXXaaa.",
    ".aaaXllllllXaaa.",
    "..aaXllllllXaa..",
    "..aaXllllllXaa..",
    "...aXXXXXXXXa...",
    "....XX....XX....",
    "....dd....dd....",
  ],
  lion: [
    "......g.g.g.....",
    "....aaaaaaaa....",
    "..aaaaaaaaaaaa..",
    ".aaaXXXXXXXXaaa.",
    ".aaXXXXXXXXXXaa.",
    "aaaXXdXXXXdXXaaa",
    "aaaXXXXXXXXXXaaa",
    "aaaXXXlddlXXXaaa",
    ".aaXXllllllXXaa.",
    ".aaaXXllllXXaaa.",
    "..aaaXXXXXXaaa..",
    "....aaaaaaaa....",
    "...XXXXXXXXXX...",
    "...XXllllllXX.Xg",
    "...XX.XXXX.XX...",
    "...dd......dd...",
  ],
  whale: [
    "................",
    "..........l.l...",
    "...........l....",
    "................",
    "....XXXXXXX..aa.",
    "..XXXXXXXXXXX.a.",
    ".XXXXXXXXXXXXXa.",
    ".XXdXXXXXXXXXXX.",
    "XXXXXXXXXXXXXXX.",
    "XllllllllllllXX.",
    ".llllllllllllX..",
    "..lllllllllll...",
    "....aa..........",
    "................",
    "................",
    "................",
  ],
};

/** Which animal each agent is. */
export const AGENT_ANIMAL: Record<string, string> = {
  "agent-1": "fox",
  "agent-2": "rabbit",
  "agent-3": "octopus",
  "agent-4": "turtle",
  "agent-5": "bear",
  "research-1": "owl",
  "research-2": "cat",
  "research-3": "frog",
  "research-4": "penguin",
  "research-5": "hedgehog",
  "research-6": "whale",
  "research-7": "lion",
};

const hashId = (s: string) => [...s].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7);

/** Species of an agent: its roster choice, else the fixed default for its id, else one by hash. */
export function speciesOf(agentId: string, animal?: string): Species {
  return SPECIES_BY_ID.get(animal ?? "") ?? SPECIES_BY_ID.get(AGENT_ANIMAL[agentId] ?? "") ?? SPECIES[hashId(agentId) % SPECIES.length];
}
export const animalOf = (agentId: string, animal?: string) => speciesOf(agentId, animal).name;

/** A drawable animal: 16x16 rows of palette keys and the color of each key. */
export interface Look { rows: string[]; pal: Record<SpriteKey, string>; name: string }

const rgbOf = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
const hexOf = (c: number[]) => `#${c.map((v) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, "0")).join("")}`;
const lum = (hex: string) => { const [r, g, b] = rgbOf(hex); return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255; };
const mix = (hex: string, to: string, t: number) => { const a = rgbOf(hex), b = rgbOf(to); return hexOf(a.map((v, i) => v + (b[i] - v) * t)); };
const isHex = (c?: string) => !!c && /^#[0-9a-f]{6}$/i.test(c);

/** Which body pixels a coat pattern recolors. */
const PATTERN: Record<string, (x: number, y: number) => boolean> = {
  stripes: (x, y) => y >= 3 && x % 3 === 1,
  spots: (x, y) => (x * 7 + y * 13) % 11 === 0 || (x * 5 + y * 3) % 13 === 0,
  patches: (x, y) => ((x >> 2) + (y >> 2)) % 2 === 0,
  mask: (_x, y) => y >= 5 && y <= 6,
  back: (x) => x === 7 || x === 8,
};

/** An agent's look: species template, everyday colors, coat pattern, user overrides. */
export function lookOf(agentId: string, animal?: string, colors?: string[]): Look {
  const s = speciesOf(agentId, animal);
  const body = isHex(colors?.[0]) ? colors![0] : s.body;
  const belly = isHex(colors?.[1]) ? colors![1] : s.belly;
  const dark = lum(body) < 0.2;
  const base = ANIMALS[s.template] ?? NEW_TEMPLATES[s.template] ?? ANIMALS.fox;
  const hit = s.pattern ? PATTERN[s.pattern] : undefined;
  const rows = hit ? base.map((r, y) => [...r].map((k, x) => (k === "X" && hit(x, y) ? "p" : k)).join("")) : base;
  return {
    rows,
    name: s.name,
    pal: {
      X: body,
      a: dark ? mix(body, "#ffffff", 0.18) : mix(body, "#000000", 0.28),
      l: belly,
      d: dark ? "#e8e4da" : "#1f1e1d",
      g: "#f2b33a",
      p: s.patternColor ?? mix(body, "#000000", 0.5),
    },
  };
}
export const spriteRows = (agentId: string) => lookOf(agentId).rows;

/** Horizontal runs of one color: fewer rects to draw. */
export function spriteRuns(rows: string[]): { x: number; y: number; w: number; k: SpriteKey }[] {
  const out: { x: number; y: number; w: number; k: SpriteKey }[] = [];
  rows.forEach((row, y) => {
    let x = 0;
    while (x < row.length) {
      const k = row[x];
      let w = 1;
      while (x + w < row.length && row[x + w] === k) w++;
      if (k !== ".") out.push({ x, y, w, k: k as SpriteKey });
      x += w;
    }
  });
  return out;
}
