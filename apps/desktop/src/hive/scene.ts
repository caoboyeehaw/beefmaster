// The Hive: a 480x270 pixel world, integer-scaled to the window, capped at 30fps.
//
// The world renders into a 480x270 texture that is then drawn at an integer
// scale with nearest sampling. Upscaling never relies on CSS `image-rendering`,
// which some webviews (WebKitGTK, older WebKit) ignore for canvases.
// Text is not pixel art: it lives in a HUD layer above the world (see hud.ts).
//
// Layout (internal pixels):
//   x 0..144   Omega's dais (30% of the width): crowned Omega + its terminal
//   x 144..480 the floor: desks (working), test bench (verifying), lounge (idle),
//              and two pits, ARCHIVE and TRASH, where finished sessions jump in.
import { Application, Container, Graphics, RenderTexture, Sprite, Texture } from "pixi.js";
import type { Agent } from "../lib/bindings/Agent";
import { C } from "./palette";
import { Hud } from "./hud";
import { bubble, CLAWD_H, CLAWD_W, clawdFrames, crown } from "./sprites";

export const W = 480;
export const H = 270;
const DAIS = 144;
const SPEED = 30; // px per second

export interface HiveDeps {
  crew(): Agent[];
  projectName(): string;
  terminalLines(): string[];
  onAgentClick(id: string): void;
  reap(id: string): void;
}

const DESKS = [170, 226, 282].flatMap((x) => [60, 112].map((y) => ({ x, y })));
const BENCH = [370, 394, 418, 442].map((x) => ({ x, y: 86 }));
const LOUNGE = { x: 166, y: 176, w: 136, h: 62 };
const PITS = { archived: { x: 372, y: 226 }, trashed: { x: 444, y: 226 } } as const;
const DOOR = { x: 156, y: 258 };

type Ent = {
  id: string;
  root: Container;
  tag: Container; // HUD name tag, follows root
  body: Sprite;
  bubble: Sprite;
  frames: Texture[];
  x: number;
  y: number;
  tx: number;
  ty: number;
  tick: number;
  wanderAt: number;
  falling: number; // >0 while dropping into a pit
};

export async function createHive(host: HTMLElement, deps: HiveDeps) {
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

  // Integer scale in *physical* pixels, so Windows 125%/150% display scaling stays crisp.
  const fit = () => {
    const dpr = window.devicePixelRatio || 1;
    const s = Math.max(1, Math.floor(Math.min((host.clientWidth * dpr) / W, (host.clientHeight * dpr) / H)));
    app.renderer.resize(W * s, H * s);
    screen.scale.set(s);
    hud.setScale(s);
    canvas.style.width = `${(W * s) / dpr}px`;
    canvas.style.height = `${(H * s) / dpr}px`;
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
  const wallLabel = new Container();
  const terminal = new Container();
  terminal.position.set(20, 175);
  const tags = new Container();
  hud.root.addChild(wallLabel, terminal, tags);

  // Omega: the identical Clawd body at 3x, plus a separate crown prop.
  const OMEGA_Y = 104;
  const omegaFrames = clawdFrames(3);
  const omega = new Sprite(omegaFrames[0]);
  omega.position.set(Math.round(DAIS / 2 - (CLAWD_W * 3) / 2), OMEGA_Y);
  world.addChild(omega);
  const omegaCrown = new Sprite(crown(3));
  omegaCrown.position.set(Math.round(DAIS / 2 - omegaCrown.width / 2), OMEGA_Y - omegaCrown.height - 3);
  world.addChild(omegaCrown);
  const omegaTag = hud.chip("OMEGA", C.gold, C.ink);
  omegaTag.position.set(DAIS / 2, OMEGA_Y - omegaCrown.height - 6);
  hud.root.addChild(omegaTag);

  const ents = new Map<string, Ent>();
  const bubbles = { dots: bubble("dots"), hand: bubble("hand"), check: bubble("check"), zzz: bubble("zzz") };
  let lastProject = "";
  let lastTerm = "";
  let frame = 0;
  const frameTimes: number[] = [];

  const kill = (e: Ent) => {
    e.root.destroy({ children: true });
    e.tag.destroy({ children: true });
  };

  const spawn = (a: Agent): Ent => {
    const frames = clawdFrames();
    const root = new Container();
    const body = new Sprite(frames[0]);
    const tag = hud.chip(a.nickname, a.role === "verifier" ? C.tealHi : C.cream, C.ink);
    tags.addChild(tag);
    const bub = new Sprite(bubbles.dots);
    bub.position.set(CLAWD_W - 3, -18);
    bub.visible = false;
    root.addChild(body, bub);
    actors.addChild(root);
    const start = a.role === "verifier" ? { x: 470, y: 70 } : DOOR;
    return { id: a.id, root, tag, body, bubble: bub, frames, x: start.x, y: start.y, tx: start.x, ty: start.y, tick: 0, wanderAt: 0, falling: 0 };
  };

  const targetFor = (a: Agent, e: Ent, crew: Agent[], now: number) => {
    const workers = crew.filter((c) => c.role === "worker");
    const benchers = crew.filter((c) => c.activity === "verifying");
    switch (a.activity) {
      case "working":
      case "awaiting_approval": {
        const d = DESKS[Math.max(0, workers.indexOf(a)) % DESKS.length];
        return { x: d.x + 5, y: d.y + 18 };
      }
      case "verifying": {
        const b = BENCH[Math.max(0, benchers.indexOf(a)) % BENCH.length];
        return { x: b.x - 9, y: b.y };
      }
      case "archived":
      case "trashed": {
        const p = PITS[a.activity];
        return { x: p.x - 9, y: p.y - 10 };
      }
      default: {
        // idle / sleeping / walking: wander the lounge (walking roams the whole floor)
        const arrived = Math.abs(e.x - e.tx) < 1 && Math.abs(e.y - e.ty) < 1;
        if (arrived && now > e.wanderAt) {
          e.wanderAt = now + 1500 + Math.random() * 3000;
          const area = a.activity === "walking" ? { x: 160, y: 140, w: 180, h: 100 } : LOUNGE;
          return { x: area.x + Math.random() * (area.w - 16), y: area.y + Math.random() * (area.h - 14) };
        }
        return { x: e.tx, y: e.ty };
      }
    }
  };

  app.ticker.add((t) => {
    const now = performance.now();
    frameTimes.push(now);
    if (frameTimes.length > 60) frameTimes.shift();
    frame++;
    const dt = t.deltaMS / 1000;

    // Project switch: rebuild the crew.
    const pname = deps.projectName();
    if (pname !== lastProject) {
      lastProject = pname;
      ents.forEach(kill);
      ents.clear();
      wallLabel.removeChildren().forEach((c) => c.destroy({ children: true }));
      const k = hud.text("PROJECT", { color: C.dim, size: 4.5, weight: "600", spacing: 0.4 });
      const v = hud.text(pname, { color: C.cream, size: 6, weight: "600" });
      k.position.set(DAIS + 8, 3);
      v.position.set(DAIS + 8 + k.width + 4, 1.5);
      wallLabel.addChild(k, v);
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

    // Omega breathes: a 1-art-pixel (3 screen-px) bob, crown follows.
    const bob = Math.floor(frame / 30) % 2;
    omega.y = OMEGA_Y + bob * 3;
    omegaCrown.y = OMEGA_Y - omegaCrown.height - 3 + bob * 3;

    const crew = deps.crew().filter((a) => a.role !== "omega");
    const alive = new Set(crew.map((a) => a.id));
    for (const a of crew) {
      let e = ents.get(a.id);
      if (!e) {
        e = spawn(a);
        ents.set(a.id, e);
      }
      if (e.falling > 0) continue;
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
      } else if (a.activity === "archived" || a.activity === "trashed") {
        e.falling = 1;
      }
      e.tick++;
      // Walking alternates the two step frames; standing uses the stand frame
      // (working bots bob 1px while "typing").
      e.body.texture = moving ? e.frames[1 + (Math.floor(e.tick / 5) % 2)] : e.frames[0];
      e.body.y = !moving && a.activity === "working" ? Math.floor(e.tick / 12) % 2 : 0;

      const b = { working: bubbles.dots, awaiting_approval: bubbles.hand, sleeping: bubbles.zzz, verifying: a.role === "verifier" ? bubbles.check : null }[
        a.activity as string
      ];
      e.bubble.visible = !!b && (a.activity !== "working" || Math.floor(frame / 20) % 2 === 0);
      if (b) e.bubble.texture = b;
      e.bubble.y = a.activity === "awaiting_approval" ? -18 - (Math.floor(frame / 8) % 2) : -18;
      e.root.position.set(Math.round(e.x), Math.round(e.y));
      e.root.zIndex = Math.round(e.y);
      e.tag.position.set(e.root.x + CLAWD_W / 2, e.root.y - 2);
    }

    // Pit jumps: hop, shrink, fade, then reap.
    for (const e of ents.values()) {
      if (e.falling > 0) {
        e.falling += dt;
        const k = e.falling - 1;
        e.root.y = Math.round(e.y + (k < 0.15 ? -k * 40 : -6 + (k - 0.15) * 60));
        e.root.alpha = Math.max(0, 1 - k * 1.6);
        const sc = Math.max(0.2, 1 - k);
        e.root.scale.set(sc);
        e.root.x = Math.round(e.x + (CLAWD_W / 2) * (1 - sc)); // shrink toward the centre
        e.tag.visible = false;
        if (k > 0.65) {
          kill(e);
          ents.delete(e.id);
          deps.reap(e.id);
        }
      } else if (!alive.has(e.id)) {
        kill(e);
        ents.delete(e.id);
      }
    }

    app.renderer.render({ container: scene, target: rt, clear: true });
  });

  // Hit-testing in world pixels (the scene lives in a texture, so Pixi's own
  // event system can't see it). Front-most bot wins; Omega is the fallback.
  const toWorld = (ev: PointerEvent) => {
    const r = canvas.getBoundingClientRect();
    return { x: ((ev.clientX - r.left) / r.width) * W, y: ((ev.clientY - r.top) / r.height) * H };
  };
  const hit = (ev: PointerEvent): string | null => {
    const p = toWorld(ev);
    const bot = [...ents.values()]
      .filter((e) => e.falling === 0 && p.x >= e.x - 2 && p.x <= e.x + CLAWD_W + 2 && p.y >= e.y - 9 && p.y <= e.y + CLAWD_H + 2)
      .sort((a, b) => b.y - a.y)[0];
    if (bot) return bot.id;
    const inOmega = p.x >= omega.x && p.x <= omega.x + omega.width && p.y >= omegaCrown.y - 10 && p.y <= omega.y + omega.height;
    return inOmega ? (deps.crew().find((a) => a.role === "omega")?.id ?? null) : null;
  };
  const onDown = (ev: PointerEvent) => {
    const id = hit(ev);
    if (id) deps.onAgentClick(id);
  };
  const onMove = (ev: PointerEvent) => (canvas.style.cursor = hit(ev) ? "pointer" : "default");
  canvas.addEventListener("pointerdown", onDown);
  canvas.addEventListener("pointermove", onMove);

  // Test lever (pstack "build the lever"): lets Playwright and agents inspect the scene.
  (window as unknown as { __a2: unknown }).__a2 = {
    fps: () => (frameTimes.length < 2 ? 0 : (1000 * (frameTimes.length - 1)) / (frameTimes[frameTimes.length - 1] - frameTimes[0])),
    entities: () => [...ents.values()].map((e) => ({ id: e.id, x: Math.round(e.x), y: Math.round(e.y) })),
    omega: () => ({ x: omega.x, y: omega.y, w: omega.width, h: omega.height }),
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
  // Omega terminal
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
  // Test bench
  g.rect(358, 64, 108, 12).fill(C.wood);
  g.rect(358, 64, 108, 2).fill(C.woodHi);
  for (const b of BENCH) {
    g.rect(b.x - 2, 58, 4, 6).fill(C.line);
    g.rect(b.x - 1, 56, 2, 2).fill(C.green);
  }
  // Lounge rug
  g.rect(LOUNGE.x, LOUNGE.y, LOUNGE.w, LOUNGE.h).fill(0x2d2b29);
  g.rect(LOUNGE.x + 3, LOUNGE.y + 3, LOUNGE.w - 6, LOUNGE.h - 6).stroke({ color: 0x45433f, width: 1 });
  // Pits
  for (const [i, p] of [PITS.archived, PITS.trashed].entries()) {
    g.ellipse(p.x, p.y, 26, 10).fill(i === 0 ? C.tealLo : C.coralLo);
    g.ellipse(p.x, p.y + 1, 23, 8).fill(C.pit);
  }
  // Door
  g.rect(DOOR.x - 6, H - 6, 28, 6).fill(C.wallTrim);
  world.addChild(g);
}

/** Area labels: small caps-style UI text, left-aligned or centered on a pit. */
function drawLabels(hud: Hud) {
  const labels: [string, number, number, number, boolean][] = [
    ["DESKS", 170, 30, C.dim, false],
    ["TEST BENCH", 358, 45, C.dim, false],
    ["LOUNGE", LOUNGE.x + 1, LOUNGE.y - 8, C.dim, false],
    ["ARCHIVE", PITS.archived.x, PITS.archived.y - 21, C.tealHi, true],
    ["TRASH", PITS.trashed.x, PITS.trashed.y - 21, C.coralHi, true],
    ["TERMINAL", 16, 161, C.dim, false],
  ];
  for (const [s, x, y, c, center] of labels) {
    const t = hud.text(s, { color: c, size: 4.5, weight: "600", spacing: 0.4 });
    if (center) t.anchor.set(0.5, 0);
    t.position.set(x, y);
    hud.root.addChild(t);
  }
}
