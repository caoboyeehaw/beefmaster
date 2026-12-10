// Pixel art drawn procedurally from rows of palette keys; '.' is transparent.
// Agents are 8-bit animals (one per agent, lib/animals.ts) in Claude orange.
import { Texture } from "pixi.js";
import { SPRITE_SIZE, lookOf } from "../lib/animals";
import { C } from "./palette";

type Pal = Record<string, number>;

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

/** The agent's 8-bit animal in its species colors (lib/animals.ts lookOf). */
export function animalTexture(agentId: string, animal?: string, colors?: string[], scale = 1): Texture {
  const look = lookOf(agentId, animal, colors);
  const pal: Pal = Object.fromEntries(Object.entries(look.pal).map(([k, v]) => [k, parseInt(v.slice(1), 16)]));
  return texture(look.rows, pal, scale);
}
export const ANIMAL_W = SPRITE_SIZE;
export const ANIMAL_H = SPRITE_SIZE;

// Speech-bubble icons, 7x7.
const BUBBLES: Record<string, string[]> = {
  dots: [".wwwww.", "wwwwwww", "wkwkwkw", "wwwwwww", ".wwwww.", "..ww...", "..w...."],
  hand: [".yyyyy.", "yyykyyy", "yyykyyy", "yyyyyyy", "yyykyyy", ".yyyyy.", "..y...."],
  check: [".ttttt.", "tttttkt", "ttttktt", "tktkttt", "ttktttt", ".ttttt.", "..t...."],
  zzz: [".wwwww.", "wkkkkww", "wwwkwww", "wwkwwww", "wkkkkww", ".wwwww.", "..w...."],
  talk: [".wwwww.", "wkkkkkw", "wwwwwww", "wkkkwww", ".wwwww.", "...ww..", "....w.."],
};
const BUBBLE_PAL: Pal = { w: C.cream, k: C.ink, y: C.gold, t: C.tealHi };
export const bubble = (name: keyof typeof BUBBLES) => texture(BUBBLES[name], BUBBLE_PAL);
