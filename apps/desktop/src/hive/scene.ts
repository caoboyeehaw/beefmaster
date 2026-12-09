// The Hive: a 480x270 pixel world, scaled to fill its pane, capped at 30fps.
//
// The world renders into a 480x270 texture that is then drawn at an integer
// scale with nearest sampling (and the canvas fitted to the pane, see `fit`). Upscaling never relies on CSS `image-rendering`,
// which some webviews (WebKitGTK, older WebKit) ignore for canvases.
// Text is not pixel art: it lives in a HUD layer above the world (see hud.ts).
//
// Layout (internal pixels):
//   x 0..144   blackboard terminal (the crew's latest posts)
//   x 144..480 the floor: five desks (thinking), lounge (idle/paused), alert bubble (error).
// Tauri CSP forbids eval; this swaps Pixi's generated shader code for static versions.
import "pixi.js/unsafe-eval";
import { Application, Container, Graphics, RenderTexture, Sprite } from "pixi.js";
import { C, syncPalette } from "./palette";
import { Hud } from "./hud";
import { ANIMAL_H, ANIMAL_W, animalTexture, bubble } from "./sprites";

export const W = 480;
export const H = 270;
const DAIS = 144;
const SPEED = 30; // px per second

/** What the Hive needs to know about one of the five agents. */
export interface HiveAgent {
  id: string;
  nickname: string;
  activity: "working" | "idle" | "sleeping" | "alert";
  /** Species id and color overrides (roster); empty = the default for the id. */
  animal?: string;
  colors?: string[];
}
const lookKey = (a: HiveAgent) => `${a.nickname}|${a.animal ?? ""}|${(a.colors ?? []).join(",")}`;

export interface HiveDeps {
  crew(): HiveAgent[];
  title(): string;
  terminalLines(): string[];
  onAgentClick(id: string): void;
}

const DESKS = [170, 226, 282, 338, 394].map((x, i) => ({ x, y: i % 2 ? 112 : 60 }));
const LOUNGE = { x: 166, y: 176, w: 136, h: 62 };
const DOOR = { x: 156, y: 258 };

type Ent = {
  id: string;
  key: string;
  root: Container;
  tag: Container; // HUD name tag, follows root
  body: Sprite;
  bubble: Sprite;
  x: number;
  y: number;
  tx: number;
  ty: number;
  tick: number;
  wanderAt: number;
};

export async function createHive(host: HTMLElement, deps: HiveDeps) {
  syncPalette();
  const app = new Application();
  await app.init({ width: W, height: H, background: C.ink, antialias: false, resolution: 1, roundPixels: true });
  app.ticker.maxFPS = 30;
  const canvas = app.canvas;
  canvas.style.imageRendering = "pixelated";
  canvas.dataset.testid = "hive-canvas";
  host.appendChild(canvas);

  const rt = RenderTexture.create({ width: W, height: H, scaleMode: "nearest", resolution: 1 });
  const screen = new Sprite(rt);
  const hud = new Hud();
  app.stage.addChild(screen, hud.root);

  // Fill the host. The world renders at the next integer scale up (physical pixels, so
  // Windows 125%/150% stays crisp) and the canvas is shown at the exact fit: pixel-perfect when
  // the fit is a whole number, a slight smooth downscale otherwise (never a tiny 1x island).
  const fit = () => {
    const dpr = window.devicePixelRatio || 1;
    const want = Math.max(1, Math.min((host.clientWidth * dpr) / W, (host.clientHeight * dpr) / H));
    const s = Math.ceil(want - 0.01);
    app.renderer.resize(W * s, H * s);
    screen.scale.set(s);
    hud.setScale(s);
    const whole = Math.abs(want - s) < 0.01;
    canvas.style.imageRendering = whole ? "pixelated" : "auto";
    canvas.style.width = `${(W * (whole ? s : want)) / dpr}px`;
    canvas.style.height = `${(H * (whole ? s : want)) / dpr}px`;
  };
  const ro = new ResizeObserver(fit);
  ro.observe(host);
  fit();

  const scene = new Container();
  const world = new Container();
  const actors = new Container();
  actors.sortableChildren = true;
  scene.addChild(world, actors);
  drawRoom(world);

  drawLabels(hud);
  const terminal = new Container();
  terminal.position.set(20, 175);
  const tags = new Container();
  hud.root.addChild(terminal, tags);

  const ents = new Map<string, Ent>();
  const bubbles = { dots: bubble("dots"), hand: bubble("hand"), check: bubble("check"), zzz: bubble("zzz") };
  let lastTerm = "";
  let titled = false;
  let frame = 0;
  const frameTimes: number[] = [];

  const kill = (e: Ent) => {
    e.root.destroy({ children: true });
    e.tag.destroy({ children: true });
  };

  const spawn = (a: HiveAgent): Ent => {
    const root = new Container();
    const body = new Sprite(animalTexture(a.id, a.animal, a.colors));
    const tag = hud.chip(a.nickname, C.cream, C.ink);
    tags.addChild(tag);
    const bub = new Sprite(bubbles.dots);
    bub.position.set(ANIMAL_W - 4, -9);
    bub.visible = false;
    root.addChild(body, bub);
    actors.addChild(root);
    const start = DOOR;
    return { id: a.id, key: lookKey(a), root, tag, body, bubble: bub, x: start.x, y: start.y, tx: start.x, ty: start.y, tick: 0, wanderAt: 0 };
  };

  const targetFor = (a: HiveAgent, e: Ent, crew: HiveAgent[], now: number) => {
    if (a.activity === "working" || a.activity === "alert") {
      const d = DESKS[Math.max(0, crew.indexOf(a)) % DESKS.length];
      return { x: d.x + 6, y: d.y + 14 };
    }
    // idle / sleeping: wander the lounge
    const arrived = Math.abs(e.x - e.tx) < 1 && Math.abs(e.y - e.ty) < 1;
    if (arrived && now > e.wanderAt) {
      e.wanderAt = now + 1500 + Math.random() * 3000;
      return { x: LOUNGE.x + Math.random() * (LOUNGE.w - 16), y: LOUNGE.y + 4 + Math.random() * (LOUNGE.h - 22) };
    }
    return { x: e.tx, y: e.ty };
  };

  app.ticker.add((t) => {
    const now = performance.now();
    frameTimes.push(now);
    if (frameTimes.length > 60) frameTimes.shift();
    frame++;
    const dt = t.deltaMS / 1000;

    if (!titled) {
      titled = true;
      const t = hud.text(deps.title(), { color: C.cream, size: 6, weight: "600" });
      t.position.set(DAIS + 8, 1.5);
      hud.root.addChild(t);
    }

    const term = deps.terminalLines();
    const termKey = term.join("\n");
    if (termKey !== lastTerm) {
      lastTerm = termKey;
      terminal.removeChildren().forEach((c) => c.destroy());
      term.slice(-6).forEach((line, i) => {
        const txt = hud.text(line.length > 34 ? `${line.slice(0, 33)}…` : line, { color: i === Math.min(term.length, 6) - 1 ? C.green : C.dim, size: 5, mono: true });
        txt.position.set(0, i * 7.4);
        terminal.addChild(txt);
      });
    }

    const crew = deps.crew();
    const alive = new Set(crew.map((a) => a.id));
    for (const a of crew) {
      let e = ents.get(a.id);
      if (e && e.key !== lookKey(a)) {
        // Renamed or recolored: respawn in place.
        const { x, y } = e;
        kill(e);
        e = spawn(a);
        e.x = x; e.y = y;
        ents.set(a.id, e);
      }
      if (!e) {
        e = spawn(a);
        ents.set(a.id, e);
      }
      const tgt = targetFor(a, e, crew, now);
      e.tx = tgt.x;
      e.ty = tgt.y;
      const dx = e.tx - e.x;
      const dy = e.ty - e.y;
      const dist = Math.hypot(dx, dy);
      const moving = dist > 0.5;
      if (moving) {
        const step = Math.min(dist, SPEED * dt);
        e.x += (dx / dist) * step;
        e.y += (dy / dist) * step;
      }
      e.tick++;
      // Walking hops 1px every few frames; working bots bob 1px while "typing".
      e.body.y = moving ? -(Math.floor(e.tick / 5) % 2) : a.activity === "working" ? Math.floor(e.tick / 12) % 2 : 0;

      const b = { working: bubbles.dots, alert: bubbles.hand, sleeping: bubbles.zzz }[a.activity as string];
      e.bubble.visible = !!b && (a.activity !== "working" || Math.floor(frame / 20) % 2 === 0);
      if (b) e.bubble.texture = b;
      e.bubble.y = a.activity === "alert" ? -9 - (Math.floor(frame / 8) % 2) : -9;
      e.root.position.set(Math.round(e.x), Math.round(e.y));
      e.root.zIndex = Math.round(e.y);
      e.tag.position.set(e.root.x + ANIMAL_W / 2, e.root.y - 2);
    }

    for (const e of ents.values()) {
      if (!alive.has(e.id)) {
        kill(e);
        ents.delete(e.id);
      }
    }

    app.renderer.render({ container: scene, target: rt, clear: true });
  });

  // Hit-testing in world pixels (the scene lives in a texture, so Pixi's own
  // event system can't see it). Front-most bot wins.
  const toWorld = (ev: PointerEvent) => {
    const r = canvas.getBoundingClientRect();
    return { x: ((ev.clientX - r.left) / r.width) * W, y: ((ev.clientY - r.top) / r.height) * H };
  };
  const hit = (ev: PointerEvent): string | null => {
    const p = toWorld(ev);
    const bot = [...ents.values()]
      .filter((e) => p.x >= e.x - 2 && p.x <= e.x + ANIMAL_W + 2 && p.y >= e.y - 9 && p.y <= e.y + ANIMAL_H + 2)
      .sort((a, b) => b.y - a.y)[0];
    return bot ? bot.id : null;
  };
  const onDown = (ev: PointerEvent) => {
    const id = hit(ev);
    if (id) deps.onAgentClick(id);
  };
  const onMove = (ev: PointerEvent) => (canvas.style.cursor = hit(ev) ? "pointer" : "default");
  canvas.addEventListener("pointerdown", onDown);
  canvas.addEventListener("pointermove", onMove);

  // Test lever (pstack "build the lever"): lets Playwright and agents inspect the scene.
  (window as unknown as { __bm: unknown }).__bm = {
    fps: () => (frameTimes.length < 2 ? 0 : (1000 * (frameTimes.length - 1)) / (frameTimes[frameTimes.length - 1] - frameTimes[0])),
    entities: () => [...ents.values()].map((e) => ({ id: e.id, x: Math.round(e.x), y: Math.round(e.y) })),
  };

  return () => {
    ro.disconnect();
    canvas.removeEventListener("pointerdown", onDown);
    canvas.removeEventListener("pointermove", onMove);
    scene.destroy({ children: true });
    hud.root.destroy({ children: true });
    rt.destroy(true);
    app.destroy(true, { children: true, texture: true });
  };
}

function drawRoom(world: Container) {
  const g = new Graphics();
  // Floor tiles
  for (let y = 22; y < H; y += 16)
    for (let x = DAIS; x < W; x += 16) g.rect(x, y, 16, 16).fill(((x + y) / 16) % 2 ? C.floorA : C.floorB);
  // Wall
  g.rect(DAIS, 0, W - DAIS, 22).fill(C.wall);
  g.rect(DAIS, 20, W - DAIS, 2).fill(C.wallTrim);
  // Dais
  g.rect(0, 0, DAIS, H).fill(C.panel);
  g.rect(DAIS - 2, 0, 2, H).fill(C.line);
  g.rect(16, 150, DAIS - 32, 6).fill(C.wallTrim);
  // Blackboard terminal
  g.rect(14, 170, DAIS - 28, 52).fill(C.line);
  g.rect(16, 172, DAIS - 32, 48).fill(C.screen);
  g.rect(60, 222, 24, 6).fill(C.line);
  // Desks with monitors
  for (const d of DESKS) {
    g.rect(d.x, d.y, 28, 12).fill(C.wood);
    g.rect(d.x, d.y, 28, 2).fill(C.woodHi);
    g.rect(d.x + 8, d.y - 10, 12, 9).fill(C.line);
    g.rect(d.x + 9, d.y - 9, 10, 7).fill(C.screen);
    g.rect(d.x + 13, d.y - 1, 2, 1).fill(C.line);
  }
  // Lounge rug
  g.rect(LOUNGE.x, LOUNGE.y, LOUNGE.w, LOUNGE.h).fill(0x2d2b29);
  g.rect(LOUNGE.x + 3, LOUNGE.y + 3, LOUNGE.w - 6, LOUNGE.h - 6).stroke({ color: 0x45433f, width: 1 });
  // Door
  g.rect(DOOR.x - 6, H - 6, 28, 6).fill(C.wallTrim);
  world.addChild(g);
}

/** Area labels: small caps-style UI text, left-aligned. */
function drawLabels(hud: Hud) {
  const labels: [string, number, number, number, boolean][] = [
    ["DESKS", 170, 30, C.dim, false],
    ["LOUNGE", LOUNGE.x + 1, LOUNGE.y - 8, C.dim, false],
    ["BLACKBOARD", 16, 161, C.dim, false],
  ];
  for (const [s, x, y, c, center] of labels) {
    const t = hud.text(s, { color: c, size: 4.5, weight: "600", spacing: 0.4 });
    if (center) t.anchor.set(0.5, 0);
    t.position.set(x, y);
    hud.root.addChild(t);
  }
}
