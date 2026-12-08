// Placeholder pixel art, drawn procedurally until the Aseprite sprites land (P3).
// Each sprite is rows of palette keys; '.' is transparent.
import { Texture } from "pixi.js";
import { C } from "./palette";

type Pal = Record<string, number>;

// Clawd, derived from Claude Code's own terminal logo glyphs:
//    ▐▛███▜▌
//   ▝▜█████▛▘
//     ▘▘ ▝▝
// Each glyph cell is a 2x2 quadrant block; terminal cells are ~1:2, so every
// quadrant row is doubled to get square pixels. Result: 18x10.
// EVERY bot uses this exact sprite and color. Roles are shown only by name-tag
// colour and separate props (Omega's crown, bubbles), never by redrawing the body.
// Clawd is Anthropic's character; this is fan art (see README "Not affiliated").
const HEAD = "...XXXXXXXXXXXX...";
const EYES = "...XXeXXXXXXeXX...";
const ARMS = ".XXXXXXXXXXXXXXXX.";
const BODY = "...XXXXXXXXXXXX...";
const LEGS = "....X.X....X.X....";
const LEFT_UP = "...........X.X....";
const RIGHT_UP = "....X.X...........";
const top = [HEAD, HEAD, EYES, EYES, ARMS, ARMS, BODY, BODY];
export const CLAWD_W = 18;
export const CLAWD_H = 10;
const CLAWD_STAND = [...top, LEGS, LEGS];
const CLAWD_STEP_A = [...top, LEGS, LEFT_UP];
const CLAWD_STEP_B = [...top, LEGS, RIGHT_UP];
const CLAWD_PAL: Pal = { X: C.clawd, e: C.ink };

const CROWN = ["g.g.g.g", "ggggggg", "ggggggg"];

export function texture(rows: string[], pal: Pal, scale = 1): Texture {
  const w = rows[0].length;
  const h = rows.length;
  const cv = document.createElement("canvas");
  cv.width = w * scale;
  cv.height = h * scale;
  const g = cv.getContext("2d")!;
  rows.forEach((row, y) =>
    [...row].forEach((k, x) => {
      const col = pal[k];
      if (col === undefined) return;
      g.fillStyle = `#${col.toString(16).padStart(6, "0")}`;
      g.fillRect(x * scale, y * scale, scale, scale);
    }),
  );
  const t = Texture.from(cv);
  t.source.scaleMode = "nearest";
  return t;
}

/** [stand, stepA, stepB] at the given integer scale. Identical for every bot. */
export function clawdFrames(scale = 1): Texture[] {
  return [CLAWD_STAND, CLAWD_STEP_A, CLAWD_STEP_B].map((rows) => texture(rows, CLAWD_PAL, scale));
}

/** Omega's crown: a separate prop drawn above the (identical) body. */
export const crown = (scale = 1) => texture(CROWN, { g: C.gold }, scale);

// Speech-bubble icons, 7x7.
const BUBBLES: Record<string, string[]> = {
  dots: [".wwwww.", "wwwwwww", "wkwkwkw", "wwwwwww", ".wwwww.", "..ww...", "..w...."],
  hand: [".yyyyy.", "yyykyyy", "yyykyyy", "yyyyyyy", "yyykyyy", ".yyyyy.", "..y...."],
  check: [".ttttt.", "tttttkt", "ttttktt", "tktkttt", "ttktttt", ".ttttt.", "..t...."],
  zzz: [".wwwww.", "wkkkkww", "wwwkwww", "wwkwwww", "wkkkkww", ".wwwww.", "..w...."],
};
const BUBBLE_PAL: Pal = { w: C.cream, k: C.ink, y: C.gold, t: C.tealHi };
export const bubble = (name: keyof typeof BUBBLES) => texture(BUBBLES[name], BUBBLE_PAL);
