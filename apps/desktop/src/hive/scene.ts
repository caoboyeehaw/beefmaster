// The Hive: a 560x320 pixel building, scaled to fill its pane, capped at 30fps.
//
// The world renders into a 560x320 texture that is then drawn at an integer
// scale with nearest sampling (and the canvas fitted to the pane, see `fit`). Upscaling never relies on CSS `image-rendering`,
// which some webviews (WebKitGTK, older WebKit) ignore for canvases.
// Text is not pixel art: it lives in a HUD layer above the world (see hud.ts).
//
// Layout (internal pixels):
//   x 0..300    OFFICE: eight trading desks; lounge and the blackboard side by side below.
//   x 300..306  wall with an open corridor (y 150..196) and the front door below it.
//   x 306..560  LAB (six research benches) and RESEARCH CENTER (library) below.
//
// RTS controls: click selects (shift adds), drag on the floor box-selects, drag an agent onto a
// desk or bench to station it there (the caller opens its chat), right-click sends the
// selection, double-click opens a chat. Dropping an agent in the lounge or library releases it.
// An agent sent to a bare spot on the floor walks home after 10 s there with nothing to do.
// Tauri CSP forbids eval; this swaps Pixi's generated shader code for static versions.
import "pixi.js/unsafe-eval";
import { Application, Container, Graphics, RenderTexture, Sprite } from "pixi.js";
import { C, syncPalette } from "./palette";
import { EXCUSES } from "./excuses";
import { Hud } from "./hud";
import { ANIMAL_H, ANIMAL_W, animalTexture, bubble } from "./sprites";

export const W = 560;
export const H = 320;
const SPEED = 34; // px per second
const TOP = 26; // wall height
const IDLE_HOME_MS = 10_000; // a trader sent to the floor with nothing to do heads home after this

/** What the Hive needs to know about one agent (trading crew or research team). */
export interface HiveAgent {
  id: string;
  nickname: string;
  activity: "working" | "idle" | "sleeping" | "alert";
  team?: "trading" | "research";
  /** Species id and color overrides (roster); empty = the default for the id. */
  animal?: string;
  colors?: string[];
  /** No brain to work with: out of Claude usage, or no Claude CLI / login at all. */
  mood?: "dementia" | "unemployed";
}
const lookKey = (a: HiveAgent) => `${a.nickname}|${a.animal ?? ""}|${(a.colors ?? []).join(",")}`;

export interface HiveDeps {
  crew(): HiveAgent[];
  title(): string;
  terminalLines(): string[];
  /** Double-click on an agent. */
  onAgentClick(id: string): void;
  /** Agents were stationed at a desk or bench (drag-drop or right-click). */
  onOrder?(ids: string[], station: string): void;
}

interface Rect { x: number; y: number; w: number; h: number }
interface Station { id: string; label: string; kind: "desk" | "bench"; x: number; y: number; w: number }

const DESKS: Station[] = Array.from({ length: 8 }, (_, i) => ({ id: `desk-${i + 1}`, label: `Desk ${i + 1}`, kind: "desk" as const, x: 20 + (i % 4) * 70, y: i < 4 ? 64 : 124, w: 32 }));
const BENCHES: Station[] = Array.from({ length: 6 }, (_, i) => ({ id: `bench-${i + 1}`, label: `Lab bench ${i + 1}`, kind: "bench" as const, x: 324 + (i % 3) * 76, y: i < 3 ? 64 : 124, w: 44 }));
const STATIONS = [...DESKS, ...BENCHES];
const OFFICE: Rect = { x: 0, y: TOP, w: 300, h: H - TOP };
const LAB: Rect = { x: 306, y: TOP, w: W - 306, h: H - TOP };
const LOUNGE: Rect = { x: 12, y: 206, w: 140, h: 100 };
const BOARD: Rect = { x: 164, y: 204, w: 128, h: 72 };
const LIBRARY: Rect = { x: 322, y: 206, w: 226, h: 100 };
/** Where idle researchers wander: the library floor below the shelves. */
const READING: Rect = { x: LIBRARY.x, y: LIBRARY.y + 22, w: LIBRARY.w, h: LIBRARY.h - 22 };
const DOOR = { x: 295, y: H - 4 };
const CORRIDOR = { y0: 150, y1: 196 };

/** Where an agent stands at a station (in front of the desk, on the chair). */
const spot = (s: Station, k = 0) => ({ x: s.x + s.w / 2 - ANIMAL_W / 2 + (k % 3) * 7 - (k ? 7 : 0), y: s.y + 8 + Math.floor(k / 3) * 4 });
const inRect = (r: Rect, x: number, y: number) => x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h;
const stationAt = (x: number, y: number) => STATIONS.find((s) => x >= s.x - 6 && x <= s.x + s.w + 6 && y >= s.y - 16 && y <= s.y + 28);

/** Where an agent was sent. Floor orders (no station) count `idleSince` and lapse after IDLE_HOME_MS. */
type Order = { x: number; y: number; station?: string; idleSince?: number };
// Survive a theme rebuild of the scene.
const orders = new Map<string, Order>();
const selected = new Set<string>();
/** Where each agent stood when the Hive was last shown: the view picks up where it left off. */
const saved = new Map<string, { x: number; y: number }>();

/** Camera: zoom and the view's top-left in world pixels. Survives switching tabs. */
const MIN_ZOOM = 1;
const MAX_ZOOM = 4;
const cam = { z: 1, x: 0, y: 0 };
const clampCam = () => {
  cam.z = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, cam.z));
  cam.x = Math.max(0, Math.min(W - W / cam.z, cam.x));
  cam.y = Math.max(0, Math.min(H - H / cam.z, cam.y));
};
/** Zoom by `f` keeping world point (px, py) under the same screen spot (default: the view's center). */
const zoomAt = (f: number, px = cam.x + W / cam.z / 2, py = cam.y + H / cam.z / 2) => {
  const fx = (px - cam.x) / (W / cam.z), fy = (py - cam.y) / (H / cam.z);
  cam.z *= f;
  clampCam();
  cam.x = px - fx * (W / cam.z);
  cam.y = py - fy * (H / cam.z);
  clampCam();
};
/** Zoom buttons over the Hive. */
export const hiveCamera = {
  zoom: (f: number) => zoomAt(f),
  reset: () => { cam.z = 1; cam.x = 0; cam.y = 0; },
  zoomLevel: () => cam.z,
};

/** Agents in a chat with the helper: they stand still and show a speech bubble. */
const talking = new Set<string>();
type Box = { left: number; top: number; right: number; bottom: number };
/** The Hive as the helper (a DOM element over the app) sees it: where agents are on screen.
 *  Live while a Hive is mounted. */
export const hiveLink: {
  agents: () => { id: string; team: string }[];
  locate: (id: string) => Box | null;
  hit: (clientX: number, clientY: number) => string | null;
  talk: (id: string, on: boolean) => void;
} = {
  agents: () => [],
  locate: () => null,
  hit: () => null,
  talk: (id, on) => { if (on) talking.add(id); else talking.delete(id); },
};

type Ent = {
  id: string;
  key: string;
  team: "trading" | "research";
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
  arrivedAt: number;
  /** "DEMENTIA" / "UNEMPLOYED" tag over the head, and a refusal line when clicked. */
  mood: Container | null;
  moodKey: string;
  say: Container | null;
  sayUntil: number;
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
  const under = new Graphics(); // selection brackets, drop-target highlight
  const actors = new Container();
  actors.sortableChildren = true;
  const over = new Graphics(); // drag box
  scene.addChild(world, under, actors, over);
  drawBuilding(world);
  drawLabels(hud);
  // Blackboard: whole posts, word-wrapped; when they overflow the board they scroll slowly
  // from the oldest to the newest, pause, and start over.
  const terminal = new Container();
  terminal.position.set(BOARD.x + 5, BOARD.y + 6);
  const termMask = new Graphics().rect(BOARD.x + 4, BOARD.y + 5, BOARD.w - 8, BOARD.h - 10).fill(0xffffff);
  terminal.mask = termMask;
  let termH = 0;
  let termScrollAt = 0;
  const tags = new Container();
  hud.root.addChild(termMask, terminal, tags);

  const ents = new Map<string, Ent>();
  const bubbles = { dots: bubble("dots"), hand: bubble("hand"), check: bubble("check"), zzz: bubble("zzz"), talk: bubble("talk") };
  let lastTerm = "";
  let titled = false;
  let frame = 0;
  const frameTimes: number[] = [];

  const kill = (e: Ent) => {
    e.root.destroy({ children: true });
    e.tag.destroy({ children: true });
    e.mood?.destroy({ children: true });
    e.say?.destroy({ children: true });
  };
  const moods = new Map<string, string>();
  const mountedAt = performance.now();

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
    const y = DOOR.y - ANIMAL_H;
    return { id: a.id, key: lookKey(a), team: a.team ?? "trading", root, tag, body, bubble: bub, x: DOOR.x, y, tx: DOOR.x, ty: y, tick: 0, wanderAt: 0, arrivedAt: 0, mood: null, moodKey: "", say: null, sayUntil: 0 };
  };

  const wanderIn = (r: Rect) => ({ x: r.x + 4 + Math.random() * (r.w - ANIMAL_W - 8), y: r.y + 10 + Math.random() * (r.h - ANIMAL_H - 14) });

  const targetFor = (a: HiveAgent, e: Ent, team: HiveAgent[], now: number) => {
    if (talking.has(a.id)) return { x: e.x, y: e.y };
    const o = orders.get(a.id);
    if (o && !o.station) {
      // Sent to a spot on the floor: once there with nothing to do for IDLE_HOME_MS, walk home.
      const busy = a.activity === "working" || a.activity === "alert";
      const here = Math.hypot(o.x - e.x, o.y - e.y) < 1;
      if (busy || !here) o.idleSince = 0;
      else if (!o.idleSince) o.idleSince = now;
      else if (now - o.idleSince > IDLE_HOME_MS) orders.delete(a.id);
    }
    if (orders.has(a.id)) return o!;
    const research = e.team === "research";
    if (a.activity === "working" || a.activity === "alert") {
      const list = research ? BENCHES : DESKS;
      return spot(list[Math.max(0, team.indexOf(a)) % list.length]);
    }
    // idle / sleeping: wander the lounge (traders) or the library (researchers); sleepers stay put.
    const arrived = Math.abs(e.x - e.tx) < 1 && Math.abs(e.y - e.ty) < 1;
    const home = research ? READING : LOUNGE;
    const outside = !inRect(home, e.tx + ANIMAL_W / 2, e.ty + ANIMAL_H / 2);
    if (outside || (arrived && now > e.wanderAt && a.activity !== "sleeping")) {
      e.wanderAt = now + 2000 + Math.random() * 4000;
      return wanderIn(home);
    }
    return { x: e.tx, y: e.ty };
  };

  // Pointer state, in world pixels.
  type Drag =
    | { kind: "agent"; id: string; ox: number; oy: number; moved: boolean; sx: number; sy: number }
    | { kind: "box"; sx: number; sy: number; x: number; y: number; add: boolean }
    | { kind: "pan"; sx: number; sy: number; cx: number; cy: number; moved: boolean };
  let drag: Drag | null = null;
  let hoverStation: Station | undefined;

  app.ticker.add((t) => {
    const now = performance.now();
    frameTimes.push(now);
    if (frameTimes.length > 60) frameTimes.shift();
    frame++;
    const dt = t.deltaMS / 1000;

    if (!titled) {
      titled = true;
      const tt = hud.text(deps.title(), { color: C.cream, size: 6, weight: "600" });
      tt.position.set(8, 3);
      hud.root.addChild(tt);
    }

    const term = deps.terminalLines();
    const termKey = term.join("\n");
    if (termKey !== lastTerm) {
      lastTerm = termKey;
      terminal.removeChildren().forEach((c) => c.destroy());
      let y = 0;
      term.forEach((post, i) => {
        const last = i === term.length - 1;
        for (const line of wrap(post, TERM_COLS)) {
          const txt = hud.text(line, { color: last ? C.green : C.cream, size: 4.2, mono: true });
          txt.alpha = last ? 1 : 0.72;
          txt.position.set(0, y);
          terminal.addChild(txt);
          y += TERM_LINE;
        }
        y += 2;
      });
      termH = y;
      termScrollAt = now;
    }
    // Scroll when the posts are taller than the board: hold the top 3 s, glide down at
    // 5 px/s, hold the newest 4 s, then start over.
    const view = BOARD.h - 12;
    const spill = Math.max(0, termH - view);
    if (spill > 0) {
      const t = (now - termScrollAt) / 1000;
      const glide = spill / 5;
      const k = t < 3 ? 0 : t < 3 + glide ? (t - 3) / glide : 1;
      if (t > 7 + glide) termScrollAt = now;
      terminal.y = BOARD.y + 6 - Math.round(k * spill * 2) / 2;
    } else terminal.y = BOARD.y + 6;

    const crew = deps.crew();
    const alive = new Set(crew.map((a) => a.id));
    for (const id of [...selected]) if (!alive.has(id)) selected.delete(id);
    const teams = { trading: crew.filter((a) => (a.team ?? "trading") === "trading"), research: crew.filter((a) => a.team === "research") };
    under.clear();
    for (const a of crew) {
      let e = ents.get(a.id);
      if (e && e.key !== lookKey(a)) {
        // Renamed or recolored: respawn in place.
        const { x, y } = e;
        kill(e);
        e = spawn(a);
        e.x = x; e.y = y; e.tx = x; e.ty = y;
        ents.set(a.id, e);
      }
      if (!e) {
        e = spawn(a);
        ents.set(a.id, e);
        const was = saved.get(a.id);
        if (was || now - mountedAt < 3000) {
          // Seen before (or the Hive was just shown): agents are where they were, and anyone
          // with a job is already at it. Only a brand-new agent walks in from the door.
          const busy = a.activity === "working" || a.activity === "alert" || orders.has(a.id);
          const p = was && !busy ? was : targetFor(a, e, teams[e.team], now);
          e.x = e.tx = p.x;
          e.y = e.ty = p.y;
          e.wanderAt = now + 1500 + Math.random() * 4000;
        }
      }
      moods.set(a.id, a.mood ?? "");
      const grabbed = drag?.kind === "agent" && drag.moved && drag.id === a.id;
      let moving = false;
      if (!grabbed) {
        const tgt = targetFor(a, e, teams[e.team], now);
        e.tx = tgt.x;
        e.ty = tgt.y;
        const dx = e.tx - e.x;
        const dy = e.ty - e.y;
        const dist = Math.hypot(dx, dy);
        moving = dist > 0.5;
        if (moving) {
          const step = Math.min(dist, SPEED * dt);
          e.x += (dx / dist) * step;
          e.y += (dy / dist) * step;
          e.arrivedAt = 0;
        } else if (!e.arrivedAt) e.arrivedAt = now;
      }
      e.tick++;
      // Walking hops 1px every few frames; carried agents lift; working agents bob while "typing".
      e.body.y = grabbed ? -2 : moving ? -(Math.floor(e.tick / 5) % 2) : a.activity === "working" ? Math.floor(e.tick / 12) % 2 : 0;

      const justStationed = !!orders.get(a.id)?.station && !!e.arrivedAt && now - e.arrivedAt < 1600;
      const chatting = talking.has(a.id);
      const b = chatting ? (Math.floor(frame / 45) % 2 ? bubbles.talk : bubbles.dots) : justStationed ? bubbles.check : { working: bubbles.dots, alert: bubbles.hand, sleeping: bubbles.zzz }[a.activity as string];
      e.bubble.visible = !!b && (chatting || justStationed || a.activity !== "working" || Math.floor(frame / 20) % 2 === 0);
      if (b) e.bubble.texture = b;
      e.bubble.y = a.activity === "alert" ? -9 - (Math.floor(frame / 8) % 2) : -9;
      e.root.position.set(Math.round(e.x), Math.round(e.y));
      e.root.zIndex = grabbed ? 10_000 : Math.round(e.y);
      e.tag.position.set(e.root.x + ANIMAL_W / 2, e.root.y - 2);
      saved.set(a.id, { x: e.x, y: e.y });
      const mood = a.mood ?? "";
      if (mood !== e.moodKey) {
        e.mood?.destroy({ children: true });
        e.mood = mood ? hud.chip(mood.toUpperCase(), mood === "dementia" ? C.ink : C.cream, mood === "dementia" ? C.gold : C.red) : null;
        if (e.mood) tags.addChild(e.mood);
        e.moodKey = mood;
      }
      if (e.mood) e.mood.position.set(e.root.x + ANIMAL_W / 2, e.root.y - 10);
      if (e.say) {
        if (now > e.sayUntil) { e.say.destroy({ children: true }); e.say = null; }
        else { e.say.position.set(e.root.x + ANIMAL_W / 2, e.root.y - (e.mood ? 18 : 10)); e.say.zIndex = 1; }
      }

      if (selected.has(a.id)) {
        // Selection: a flat bracket under the feet.
        const x = Math.round(e.x) - 1, y = Math.round(e.y) + ANIMAL_H - 2;
        under.rect(x, y, ANIMAL_W + 2, 3).fill({ color: C.coral, alpha: 0.35 });
        under.rect(x, y, 3, 1).fill(C.coralHi).rect(x + ANIMAL_W - 1, y, 3, 1).fill(C.coralHi);
        under.rect(x, y + 2, 3, 1).fill(C.coralHi).rect(x + ANIMAL_W - 1, y + 2, 3, 1).fill(C.coralHi);
        const o = orders.get(a.id);
        if (o && Math.hypot(o.x - e.x, o.y - e.y) > 2) under.rect(o.x + ANIMAL_W / 2 - 2, o.y + ANIMAL_H - 1, 5, 1).fill(C.green); // destination marker
      }
    }

    for (const e of ents.values()) {
      if (!alive.has(e.id)) {
        kill(e);
        ents.delete(e.id);
        orders.delete(e.id);
      }
    }

    // Drop target while carrying an agent.
    if (hoverStation) {
      const s = hoverStation;
      under.rect(s.x - 3, s.y - 13, s.w + 6, 36).stroke({ color: C.green, width: 1, alpha: 0.9 });
    }
    over.clear();
    if (drag?.kind === "box") {
      const x = Math.min(drag.sx, drag.x), y = Math.min(drag.sy, drag.y);
      over.rect(x, y, Math.abs(drag.x - drag.sx), Math.abs(drag.y - drag.sy)).fill({ color: C.teal, alpha: 0.12 }).stroke({ color: C.tealHi, width: 1, alpha: 0.9 });
    }

    clampCam();
    scene.scale.set(cam.z);
    scene.position.set(-cam.x * cam.z, -cam.y * cam.z);
    hud.setCamera(cam.z, cam.x, cam.y);
    app.renderer.render({ container: scene, target: rt, clear: true });
  });

  /** A refusal line over an agent with no Claude to think with. */
  const sayNo = (id: string) => {
    const e = ents.get(id);
    if (!e) return;
    e.say?.destroy({ children: true });
    e.say = hud.chip(`"${EXCUSES[Math.floor(Math.random() * EXCUSES.length)]}"`, C.ink, C.cream);
    tags.addChild(e.say);
    e.sayUntil = performance.now() + 4500;
  };

  // Hit-testing in world pixels (the scene lives in a texture, so Pixi's own
  // event system can't see it). Front-most agent wins.
  const toWorld = (ev: { clientX: number; clientY: number }) => {
    const r = canvas.getBoundingClientRect();
    return { x: cam.x + ((ev.clientX - r.left) / r.width) * (W / cam.z), y: cam.y + ((ev.clientY - r.top) / r.height) * (H / cam.z) };
  };
  const hitAt = (p: { x: number; y: number }): string | null => {
    const bot = [...ents.values()]
      .filter((e) => p.x >= e.x - 2 && p.x <= e.x + ANIMAL_W + 2 && p.y >= e.y - 9 && p.y <= e.y + ANIMAL_H + 2)
      .sort((a, b) => b.y - a.y)[0];
    return bot ? bot.id : null;
  };

  /** Station agents at a desk or bench: they walk there and the caller is told. */
  const station = (ids: string[], s: Station) => {
    // Whoever already holds the station keeps it; newcomers stand beside them.
    const holders = [...orders.entries()].filter(([id, o]) => o.station === s.id && !ids.includes(id)).length;
    ids.forEach((id, k) => orders.set(id, { ...spot(s, holders + k), station: s.id }));
    deps.onOrder?.(ids, s.label);
  };
  const release = (ids: string[]) => ids.forEach((id) => orders.delete(id));
  const moveTo = (ids: string[], p: { x: number; y: number }) => {
    const s = stationAt(p.x, p.y);
    if (s) return station(ids, s);
    const home = (id: string) => (ents.get(id)?.team === "research" ? LIBRARY : LOUNGE);
    if (ids.every((id) => inRect(home(id), p.x, p.y))) return release(ids);
    ids.forEach((id, k) =>
      orders.set(id, {
        x: Math.max(2, Math.min(W - ANIMAL_W - 2, p.x - ANIMAL_W / 2 + (k % 4) * 9)),
        y: Math.max(TOP + 2, Math.min(H - ANIMAL_H - 2, p.y - ANIMAL_H / 2 + Math.floor(k / 4) * 9)),
      }),
    );
  };

  const onDown = (ev: PointerEvent) => {
    const p = toWorld(ev);
    if (ev.button === 2) {
      if (selected.size) moveTo([...selected], p);
      return;
    }
    if (ev.button === 1) {
      ev.preventDefault();
      canvas.setPointerCapture(ev.pointerId);
      drag = { kind: "pan", sx: ev.clientX, sy: ev.clientY, cx: cam.x, cy: cam.y, moved: false };
      return;
    }
    if (ev.button !== 0) return;
    canvas.setPointerCapture(ev.pointerId);
    const id = hitAt(p);
    if (id) {
      if (ev.shiftKey) {
        if (selected.has(id)) selected.delete(id);
        else selected.add(id);
      } else if (!selected.has(id)) {
        selected.clear();
        selected.add(id);
      }
      const e = ents.get(id)!;
      drag = { kind: "agent", id, ox: p.x - e.x, oy: p.y - e.y, moved: false, sx: p.x, sy: p.y };
    } else if (ev.shiftKey) {
      drag = { kind: "box", sx: p.x, sy: p.y, x: p.x, y: p.y, add: true };
    } else {
      // Drag the floor to move around the map; a click on the floor clears the selection.
      drag = { kind: "pan", sx: ev.clientX, sy: ev.clientY, cx: cam.x, cy: cam.y, moved: false };
    }
  };
  const onMove = (ev: PointerEvent) => {
    if (drag?.kind === "pan") {
      const r = canvas.getBoundingClientRect();
      if (!drag.moved && Math.hypot(ev.clientX - drag.sx, ev.clientY - drag.sy) < 4) return;
      drag.moved = true;
      cam.x = drag.cx - ((ev.clientX - drag.sx) / r.width) * (W / cam.z);
      cam.y = drag.cy - ((ev.clientY - drag.sy) / r.height) * (H / cam.z);
      clampCam();
      canvas.style.cursor = "move";
      return;
    }
    const p = toWorld(ev);
    if (drag?.kind === "agent") {
      if (!drag.moved && Math.hypot(p.x - drag.sx, p.y - drag.sy) < 3) return;
      drag.moved = true;
      const e = ents.get(drag.id);
      if (e) { e.x = p.x - drag.ox; e.y = p.y - drag.oy; }
      hoverStation = stationAt(p.x, p.y);
      canvas.style.cursor = "grabbing";
      return;
    }
    if (drag?.kind === "box") {
      drag.x = p.x;
      drag.y = p.y;
      return;
    }
    canvas.style.cursor = hitAt(p) ? "grab" : stationAt(p.x, p.y) && selected.size ? "crosshair" : "default";
  };
  const onUp = (ev: PointerEvent) => {
    const p = toWorld(ev);
    const d = drag;
    drag = null;
    hoverStation = undefined;
    canvas.style.cursor = "default";
    if (!d) return;
    if (d.kind === "pan") {
      if (!d.moved && ev.button === 0) selected.clear();
      return;
    }
    if (d.kind === "agent") {
      if (!d.moved) {
        // No Claude behind it: it tells you why it won't work.
        if (moods.get(d.id)) sayNo(d.id);
        return;
      }
      const e = ents.get(d.id);
      // The carried agent leads; the rest of the selection follows.
      const ids = selected.has(d.id) ? [d.id, ...[...selected].filter((x) => x !== d.id)] : [d.id];
      if (e) { e.tx = e.x; e.ty = e.y; }
      moveTo(ids, p);
      return;
    }
    // Box select; a tiny box is a click on the floor and clears the selection.
    const x0 = Math.min(d.sx, p.x), x1 = Math.max(d.sx, p.x), y0 = Math.min(d.sy, p.y), y1 = Math.max(d.sy, p.y);
    if (!d.add) selected.clear();
    if (x1 - x0 < 3 && y1 - y0 < 3) return;
    for (const e of ents.values()) {
      const cx = e.x + ANIMAL_W / 2, cy = e.y + ANIMAL_H / 2;
      if (cx >= x0 && cx <= x1 && cy >= y0 && cy <= y1) selected.add(e.id);
    }
  };
  const onDbl = (ev: MouseEvent) => {
    const id = hitAt(toWorld(ev));
    if (id) deps.onAgentClick(id);
  };
  const onMenu = (ev: MouseEvent) => ev.preventDefault();
  const onWheel = (ev: WheelEvent) => {
    ev.preventDefault();
    const p = toWorld(ev);
    zoomAt(ev.deltaY < 0 ? 1.2 : 1 / 1.2, p.x, p.y);
  };
  const onKey = (ev: KeyboardEvent) => {
    if (ev.key === "Escape") selected.clear();
  };
  canvas.addEventListener("pointerdown", onDown);
  canvas.addEventListener("pointermove", onMove);
  canvas.addEventListener("pointerup", onUp);
  canvas.addEventListener("pointercancel", onUp);
  canvas.addEventListener("dblclick", onDbl);
  canvas.addEventListener("contextmenu", onMenu);
  canvas.addEventListener("wheel", onWheel, { passive: false });
  window.addEventListener("keydown", onKey);

  // Test lever (pstack "build the lever"): lets Playwright and agents inspect the scene.
  const toClient = (x: number, y: number) => {
    const r = canvas.getBoundingClientRect();
    return { x: r.left + ((x - cam.x) / (W / cam.z)) * r.width, y: r.top + ((y - cam.y) / (H / cam.z)) * r.height };
  };
  (window as unknown as { __bm: unknown }).__bm = {
    fps: () => (frameTimes.length < 2 ? 0 : (1000 * (frameTimes.length - 1)) / (frameTimes[frameTimes.length - 1] - frameTimes[0])),
    entities: () =>
      [...ents.values()].map((e) => ({ id: e.id, team: e.team, x: Math.round(e.x), y: Math.round(e.y), client: toClient(e.x + ANIMAL_W / 2, e.y + ANIMAL_H / 2), station: orders.get(e.id)?.station ?? null, floor: !!orders.get(e.id) && !orders.get(e.id)!.station })),
    stations: () => STATIONS.map((s) => ({ id: s.id, label: s.label, client: toClient(s.x + s.w / 2, s.y + 4) })),
    selected: () => [...selected],
    camera: () => ({ ...cam }),
    saying: () => [...ents.values()].filter((e) => e.say).map((e) => e.id),
  };
  hiveLink.agents = () => [...ents.values()].map((e) => ({ id: e.id, team: e.team }));
  hiveLink.locate = (id) => {
    const e = ents.get(id);
    if (!e || !canvas.isConnected || !canvas.getBoundingClientRect().width) return null;
    const a = toClient(e.x, e.y), b = toClient(e.x + ANIMAL_W, e.y + ANIMAL_H);
    return { left: a.x, top: a.y, right: b.x, bottom: b.y };
  };
  hiveLink.hit = (clientX, clientY) => {
    const r = canvas.getBoundingClientRect();
    if (clientX < r.left || clientX > r.right || clientY < r.top || clientY > r.bottom) return null;
    return hitAt(toWorld({ clientX, clientY }));
  };

  return () => {
    hiveLink.agents = () => [];
    hiveLink.locate = () => null;
    hiveLink.hit = () => null;
    ro.disconnect();
    canvas.removeEventListener("pointerdown", onDown);
    canvas.removeEventListener("pointermove", onMove);
    canvas.removeEventListener("pointerup", onUp);
    canvas.removeEventListener("pointercancel", onUp);
    canvas.removeEventListener("dblclick", onDbl);
    canvas.removeEventListener("contextmenu", onMenu);
    canvas.removeEventListener("wheel", onWheel);
    window.removeEventListener("keydown", onKey);
    scene.destroy({ children: true });
    hud.root.destroy({ children: true });
    rt.destroy(true);
    app.destroy(true, { children: true, texture: true });
  };
}

/** Lab whites are white in either theme (they are objects, not surfaces). */
const WHITE = 0xf1f3f2;
const TERM_COLS = 44;
const TERM_LINE = 6.4;

/** Word-wrap to `cols` characters (long words are split). */
function wrap(text: string, cols: number): string[] {
  const out: string[] = [];
  let line = "";
  for (let w of text.split(" ")) {
    while (w.length > cols) {
      if (line) { out.push(line); line = ""; }
      out.push(w.slice(0, cols));
      w = w.slice(cols);
    }
    if (!line) line = w;
    else if (line.length + 1 + w.length <= cols) line += ` ${w}`;
    else { out.push(line); line = w; }
  }
  if (line) out.push(line);
  return out;
}
/** Mix two 0xRRGGBB colors, t in 0..1 toward b. */
const mix = (a: number, b: number, t: number) => {
  const ch = (s: number) => Math.round(((a >> s) & 255) * (1 - t) + ((b >> s) & 255) * t) << s;
  return ch(16) | ch(8) | ch(0);
};

function plant(g: Graphics, x: number, y: number) {
  g.rect(x + 2, y + 8, 8, 7).fill(C.wood).rect(x + 2, y + 8, 8, 1).fill(C.woodHi);
  const leaf = mix(C.green, C.ink, 0.25);
  g.rect(x + 4, y, 4, 8).fill(leaf).rect(x, y + 2, 4, 3).fill(leaf).rect(x + 8, y + 1, 4, 3).fill(leaf).rect(x + 2, y + 4, 8, 3).fill(C.green);
}

function drawBuilding(world: Container) {
  const g = new Graphics();
  const plank = mix(C.wood, C.ink, 0.72), plankHi = mix(C.wood, C.ink, 0.66);
  // Office floor: wood planks with staggered seams.
  for (let y = TOP; y < H; y += 8) {
    const odd = ((y - TOP) / 8) % 2;
    g.rect(OFFICE.x, y, OFFICE.w, 8).fill(odd ? plank : plankHi);
    for (let x = odd * 24; x < OFFICE.w; x += 48) g.rect(x, y, 1, 8).fill(mix(plank, C.ink, 0.4));
  }
  // Lab floor: clean tiles.
  const tileA = mix(C.ink, C.tealHi, 0.05), tileB = mix(C.ink, C.tealHi, 0.08);
  for (let y = TOP; y < H; y += 12) for (let x = LAB.x; x < W; x += 12) g.rect(x, y, 12, 12).fill(((x - LAB.x) / 12 + (y - TOP) / 12) % 2 ? tileA : tileB);
  // Research center carpet.
  g.rect(LIBRARY.x - 4, LIBRARY.y - 4, LIBRARY.w + 8, LIBRARY.h + 8).fill(mix(C.ink, C.teal, 0.12));

  // Top wall: windows and a clock (office), whiteboard and a jar shelf (lab).
  g.rect(0, 0, W, TOP).fill(C.wall);
  g.rect(0, TOP - 2, W, 2).fill(C.wallTrim);
  const sky = mix(C.ink, C.tealHi, 0.22), skyHi = mix(C.ink, C.tealHi, 0.34);
  for (const x of [120, 170, 220]) {
    g.rect(x, 5, 36, 15).fill(C.line).rect(x + 1, 6, 34, 13).fill(sky).rect(x + 1, 6, 34, 4).fill(skyHi).rect(x + 17, 6, 1, 13).fill(C.line);
  }
  g.rect(270, 7, 11, 11).fill(C.line).rect(271, 8, 9, 9).fill(C.cream).rect(275, 9, 1, 4).fill(C.ink).rect(275, 12, 3, 1).fill(C.ink);
  g.rect(330, 4, 96, 18).fill(C.line).rect(331, 5, 94, 16).fill(WHITE);
  for (let i = 0; i < 4; i++) g.rect(335 + i * 4, 8 + i * 3, 30 - i * 6, 1).fill(i % 2 ? C.coral : C.teal);
  g.rect(380, 9, 1, 9).fill(C.dim).rect(380, 17, 38, 1).fill(C.dim);
  for (let i = 0; i < 8; i++) g.rect(382 + i * 4, 16 - ((i * 7) % 6), 3, 1).fill(C.coral);
  g.rect(440, 15, 110, 2).fill(C.woodHi);
  const jar = [C.teal, C.green, C.coral, C.gold, C.tealHi];
  for (let i = 0; i < 12; i++) g.rect(444 + i * 9, 9 + (i % 3), 5, 6 - (i % 3)).fill(jar[i % jar.length]);

  // Divider wall between the wings, open at the corridor; the front door below it.
  g.rect(300, TOP, 6, CORRIDOR.y0 - TOP).fill(C.wallTrim).rect(300, CORRIDOR.y1, 6, H - CORRIDOR.y1 - 14).fill(C.wallTrim);
  g.rect(300, CORRIDOR.y0 - 2, 6, 2).fill(C.line).rect(300, CORRIDOR.y1, 6, 2).fill(C.line);
  g.rect(DOOR.x - 12, H - 6, 34, 6).fill(C.wallTrim).rect(DOOR.x - 8, H - 4, 26, 4).fill(mix(C.coral, C.ink, 0.5));

  // Desks: chair, wood top, monitor with a little chart, keyboard, mug.
  for (const d of DESKS) {
    g.rect(d.x + d.w / 2 - 6, d.y + 12, 12, 10).fill(mix(C.line, C.ink, 0.2)).rect(d.x + d.w / 2 - 6, d.y + 12, 12, 2).fill(C.line);
    g.rect(d.x, d.y, d.w, 12).fill(C.wood).rect(d.x, d.y, d.w, 2).fill(C.woodHi).rect(d.x + 1, d.y + 12, 2, 4).fill(C.wood).rect(d.x + d.w - 3, d.y + 12, 2, 4).fill(C.wood);
    g.rect(d.x + 8, d.y - 11, 16, 10).fill(C.line).rect(d.x + 9, d.y - 10, 14, 8).fill(C.screen);
    for (let i = 0; i < 6; i++) g.rect(d.x + 10 + i * 2, d.y - 4 - ((i * 5 + d.x) % 5), 2, 1).fill(i % 3 ? C.green : C.red);
    g.rect(d.x + 15, d.y - 1, 2, 1).fill(C.line).rect(d.x + 9, d.y + 3, 12, 2).fill(C.line);
    g.rect(d.x + 25, d.y + 3, 3, 3).fill(C.cream);
  }
  // Lab benches: stool, white counter, flasks, microscope, laptop.
  const counter = 0xd9dddd, counterHi = WHITE;
  BENCHES.forEach((b, i) => {
    g.rect(b.x + b.w / 2 - 6, b.y + 12, 12, 10).fill(mix(C.line, C.ink, 0.2)).rect(b.x + b.w / 2 - 6, b.y + 12, 12, 2).fill(C.line);
    g.rect(b.x, b.y, b.w, 12).fill(counter).rect(b.x, b.y, b.w, 2).fill(counterHi).rect(b.x + 2, b.y + 12, 2, 4).fill(C.line).rect(b.x + b.w - 4, b.y + 12, 2, 4).fill(C.line);
    g.rect(b.x + 3, b.y - 6, 2, 3).fill(C.dim).rect(b.x + 2, b.y - 3, 4, 3).fill(jar[i % jar.length]);
    g.rect(b.x + 8, b.y - 8, 2, 8).fill(mix(C.cream, C.teal, 0.3)).rect(b.x + 8, b.y - 4, 2, 4).fill(jar[(i + 2) % jar.length]);
    g.rect(b.x + 14, b.y - 9, 2, 7).fill(C.dim).rect(b.x + 13, b.y - 2, 6, 2).fill(C.line).rect(b.x + 16, b.y - 7, 3, 2).fill(C.dim);
    g.rect(b.x + 26, b.y - 7, 12, 7).fill(C.line).rect(b.x + 27, b.y - 6, 10, 5).fill(C.screen).rect(b.x + 25, b.y, 14, 1).fill(C.dim);
    g.rect(b.x + 28, b.y - 5, 6, 1).fill(C.tealHi).rect(b.x + 28, b.y - 3, 4, 1).fill(C.tealHi);
  });

  // Lounge: rug, couch, coffee table, lamp, coffee machine, plants.
  g.rect(LOUNGE.x, LOUNGE.y, LOUNGE.w, LOUNGE.h).fill(mix(C.coral, C.ink, 0.8));
  g.rect(LOUNGE.x + 3, LOUNGE.y + 3, LOUNGE.w - 6, LOUNGE.h - 6).stroke({ color: mix(C.coral, C.ink, 0.6), width: 1 });
  const sofa = mix(C.coral, C.ink, 0.35), sofaHi = mix(C.coral, C.ink, 0.15);
  g.rect(LOUNGE.x + 30, LOUNGE.y + 6, 70, 8).fill(sofa).rect(LOUNGE.x + 30, LOUNGE.y + 14, 70, 7).fill(sofaHi).rect(LOUNGE.x + 26, LOUNGE.y + 8, 5, 13).fill(sofa).rect(LOUNGE.x + 99, LOUNGE.y + 8, 5, 13).fill(sofa);
  g.rect(LOUNGE.x + 48, LOUNGE.y + 40, 34, 14).fill(C.wood).rect(LOUNGE.x + 48, LOUNGE.y + 40, 34, 2).fill(C.woodHi);
  g.rect(LOUNGE.x + 54, LOUNGE.y + 43, 4, 3).fill(C.cream).rect(LOUNGE.x + 66, LOUNGE.y + 44, 8, 4).fill(C.gold);
  g.rect(LOUNGE.x + 118, LOUNGE.y + 8, 2, 20).fill(C.dim).rect(LOUNGE.x + 114, LOUNGE.y + 4, 10, 5).fill(C.gold);
  g.rect(LOUNGE.x + 6, LOUNGE.y + 70, 12, 18).fill(C.line).rect(LOUNGE.x + 8, LOUNGE.y + 72, 8, 6).fill(C.screen).rect(LOUNGE.x + 10, LOUNGE.y + 80, 4, 4).fill(C.cream);
  plant(g, LOUNGE.x + 4, LOUNGE.y + 6);
  plant(g, LOUNGE.x + 122, LOUNGE.y + 78);
  plant(g, 4, TOP + 4);
  plant(g, 284, 180);

  // Blackboard on a stand, next to the lounge.
  g.rect(BOARD.x - 2, BOARD.y - 2, BOARD.w + 4, BOARD.h + 4).fill(C.wood).rect(BOARD.x - 2, BOARD.y - 2, BOARD.w + 4, 2).fill(C.woodHi);
  g.rect(BOARD.x, BOARD.y, BOARD.w, BOARD.h).fill(C.screen);
  g.rect(BOARD.x + 10, BOARD.y + BOARD.h + 2, 3, 22).fill(C.wood).rect(BOARD.x + BOARD.w - 13, BOARD.y + BOARD.h + 2, 3, 22).fill(C.wood);
  g.rect(BOARD.x + 20, BOARD.y + BOARD.h + 2, BOARD.w - 40, 3).fill(C.woodHi);
  g.rect(BOARD.x + 26, BOARD.y + BOARD.h + 1, 6, 1).fill(C.cream).rect(BOARD.x + 36, BOARD.y + BOARD.h + 1, 4, 1).fill(C.coral);

  // Research center: bookshelves, reading table, armchairs, globe.
  const books = [C.coral, C.teal, C.gold, C.green, C.tealHi, C.red, C.cream];
  for (let s = 0; s < 3; s++) {
    const x = LIBRARY.x + 4 + s * 74;
    g.rect(x, LIBRARY.y, 64, 22).fill(C.wood).rect(x + 2, LIBRARY.y + 2, 60, 8).fill(C.screen).rect(x + 2, LIBRARY.y + 12, 60, 8).fill(C.screen);
    for (let i = 0; i < 26; i++) {
      const row = i < 13 ? 0 : 1, k = i % 13, tall = (i * 3) % 2;
      g.rect(x + 3 + k * 4.5, LIBRARY.y + 3 + row * 10 + tall, 3, 7 - tall).fill(books[(i * 5 + s) % books.length]);
    }
  }
  const tx = LIBRARY.x + 92, ty = LIBRARY.y + 52;
  g.rect(tx, ty, 40, 18).fill(C.wood).rect(tx + 4, ty - 2, 32, 2).fill(C.wood).rect(tx + 4, ty + 18, 32, 2).fill(C.wood).rect(tx + 2, ty, 36, 2).fill(C.woodHi);
  g.rect(tx + 8, ty + 5, 10, 7).fill(C.cream).rect(tx + 9, ty + 6, 8, 1).fill(C.dim).rect(tx + 9, ty + 8, 6, 1).fill(C.dim).rect(tx + 24, ty + 6, 6, 6).fill(C.teal);
  const armchair = mix(C.teal, C.ink, 0.4);
  g.rect(LIBRARY.x + 30, LIBRARY.y + 54, 14, 12).fill(armchair).rect(LIBRARY.x + 30, LIBRARY.y + 52, 14, 3).fill(C.teal);
  g.rect(LIBRARY.x + 180, LIBRARY.y + 54, 14, 12).fill(armchair).rect(LIBRARY.x + 180, LIBRARY.y + 52, 14, 3).fill(C.teal);
  g.rect(LIBRARY.x + 206, LIBRARY.y + 78, 2, 12).fill(C.wood).rect(LIBRARY.x + 201, LIBRARY.y + 70, 12, 9).fill(C.teal).rect(LIBRARY.x + 203, LIBRARY.y + 72, 5, 3).fill(C.green);
  plant(g, W - 16, TOP + 4);
  plant(g, LAB.x + 4, 184);
  world.addChild(g);
}

/** Area labels and station numbers: small UI text over the world. */
function drawLabels(hud: Hud) {
  const labels: [string, number, number][] = [
    ["OFFICE", 20, 30],
    ["LOUNGE", LOUNGE.x + 1, LOUNGE.y - 8],
    ["BLACKBOARD", BOARD.x, BOARD.y - 10],
    ["LAB", LAB.x + 18, 30],
    ["RESEARCH CENTER", LIBRARY.x, LIBRARY.y - 12],
  ];
  for (const [s, x, y] of labels) {
    const t = hud.text(s, { color: C.dim, size: 4.5, weight: "600", spacing: 0.4 });
    t.position.set(x, y);
    hud.root.addChild(t);
  }
  for (const s of STATIONS) {
    const t = hud.text(s.kind === "desk" ? s.id.slice(5) : `L${s.id.slice(6)}`, { color: C.dim, size: 3.8, mono: true });
    t.anchor.set(0.5, 0);
    t.position.set(s.x + s.w / 2, s.y + 4.5);
    t.alpha = 0.8;
    hud.root.addChild(t);
  }
}
