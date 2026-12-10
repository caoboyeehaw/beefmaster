// Crisp text over the pixel world. The art is 8-bit; the text is not.
//
// The HUD is a container on the stage, above the upscaled world sprite, scaled by
// the same integer factor. Children are placed in world pixels, but text is
// rasterized at the screen scale (`resolution = s`), so it stays sharp at any size.
import { Container, Graphics, Text } from "pixi.js";

/** The DOM's current font stacks (Settings can switch to ALPHAZEFA); fall back to VS Code's. */
const cssFont = (name: string, fallback: string) =>
  (typeof document !== "undefined" && getComputedStyle(document.documentElement).getPropertyValue(name).trim()) || fallback;

/** VS Code's workbench (UI) font stack. Mirrors `--font-ui` in styles.css. */
export const UI_FONT_DEFAULT = '-apple-system, BlinkMacSystemFont, "Segoe WPC", "Segoe UI", system-ui, Ubuntu, "Droid Sans", sans-serif';
/** VS Code's default editor font stack. Mirrors `--font-mono` in styles.css. */
export const MONO_FONT_DEFAULT = 'Consolas, "Courier New", Menlo, Monaco, "Droid Sans Mono", monospace';

type TextOpts = { color: number; size?: number; mono?: boolean; weight?: "400" | "600"; spacing?: number };

export class Hud {
  readonly root = new Container();
  private texts = new Set<Text>();
  private res = 1;
  private s = 1;
  private cam = { z: 1, x: 0, y: 0 };

  /** Call from the resize handler with the world's integer scale (physical px). */
  setScale(s: number) {
    this.s = s;
    this.apply();
  }

  /** Follow the camera: zoom `z`, view's top-left at world (x, y). */
  setCamera(z: number, x: number, y: number) {
    this.cam = { z, x, y };
    this.apply();
  }

  private apply() {
    const { z, x, y } = this.cam;
    this.root.scale.set(this.s * z);
    this.root.position.set(-x * z * this.s, -y * z * this.s);
    const res = Math.min(8, this.s * z);
    if (res !== this.res) {
      this.res = res;
      for (const t of this.texts) t.resolution = res;
    }
  }

  text(str: string, o: TextOpts): Text {
    const t = new Text({
      text: str,
      resolution: this.res,
      style: {
        fontFamily: o.mono ? cssFont("--font-mono", MONO_FONT_DEFAULT) : cssFont("--font-ui", UI_FONT_DEFAULT),
        fontSize: o.size ?? 5,
        fontWeight: o.weight ?? "400",
        letterSpacing: o.spacing ?? 0,
        fill: o.color,
      },
    });
    this.texts.add(t);
    t.on("destroyed", () => this.texts.delete(t));
    return t;
  }

  /** A flat, square-cornered name tag: text on a solid plate, centered on x, bottom at y. */
  chip(str: string, color: number, bg: number): Container {
    const c = new Container();
    const t = this.text(str, { color, size: 4.5, weight: "600" });
    const padX = 1.5;
    const w = Math.ceil(t.width + padX * 2);
    const h = 7;
    const plate = new Graphics().rect(0, 0, w, h).fill({ color: bg, alpha: 0.85 });
    t.position.set(padX, (h - t.height) / 2);
    c.addChild(plate, t);
    c.pivot.set(w / 2, h);
    return c;
  }
}
