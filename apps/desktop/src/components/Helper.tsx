// The helper: a small pixel buddy in Claude orange that lives in the bottom-right corner.
// Click it to chat (Sonnet at medium effort by default, Settings > Helper). It walks over to
// things and points at them, and runs the action tags its replies carry ([[tab:..]],
// [[point:..]], [[open:..]], [[chat:..]]). It never places orders.
import { For, Show, createEffect, createSignal, on, onCleanup, onMount } from "solid-js";
import { call } from "../lib/backend";
import { TABS, setChatWith, setPopup, setTab, tab } from "../lib/store";
import type { HelperSettings, Visit } from "../lib/types";
import { hiveLink } from "../hive/scene";
import { ChatWindow } from "./ChatWindow";

// An original 16x16 character: round body, antenna with a spark, big eyes, stubby arms.
// Keys: X body, a shade, w eye white, k ink, p cheek, g spark; '.' transparent.
const BODY = [
  ".......g........",
  "......ggg.......",
  ".......g........",
  ".......a........",
  ".....XXXXXX.....",
  "...XXXXXXXXXX...",
  "..XXXXXXXXXXXX..",
  "..XXwwXXXXwwXX..",
  "..XXwwXXXXwwXX..",
  ".aXXXXXXXXXXXXa.",
  ".aXpXXXkkXXXpXa.",
  "..XXXXXXXXXXXX..",
  "...aXXXXXXXXa...",
  "....aaXXXXaa....",
];
const FEET = { stand: ["....XX....XX....", "....aa....aa...."], stepA: ["...XX......XX...", "...aa......aa..."], stepB: [".....XX..XX.....", ".....aa..aa....."], dangle: ["....a......a....", "................"] };
const FILL: Record<string, string> = { X: "var(--helper-body)", a: "var(--helper-shade)", w: "var(--helper-eye)", k: "var(--helper-ink)", p: "var(--helper-cheek)", g: "var(--gold)", G: "var(--helper-eye)" };

export type Feet = keyof typeof FEET;
export type Eyes = "open" | "blink" | "happy" | "wide";
export interface Look {
  feet?: Feet;
  leftArm?: boolean; // raised
  rightArm?: boolean;
  eyes?: Eyes;
  /** Pupil offset inside each 2x2 eye: x 0 left / 1 right, y 0 up / 1 down. */
  pupil?: [number, number];
  blush?: boolean;
  spark?: boolean;
  mouth?: "smile" | "open";
}

function rows(l: Look): string[] {
  const g = BODY.map((r) => [...r]);
  const put = (y: number, x: number, c: string) => { g[y][x] = c; };
  if (l.leftArm) { put(9, 1, "."); put(10, 1, "."); put(6, 1, "a"); put(7, 1, "a"); }
  if (l.rightArm) { put(9, 14, "."); put(10, 14, "."); put(6, 14, "a"); put(7, 14, "a"); }
  const eyes = l.eyes ?? "open";
  const fill = (y: number, xs: number[], c: string) => xs.forEach((x) => put(y, x, c));
  if (eyes === "blink") {
    fill(7, [4, 5, 10, 11], "X"); fill(8, [4, 5, 10, 11], "k");
  } else if (eyes === "happy") {
    fill(7, [4, 5, 10, 11], "k"); fill(8, [4, 5, 10, 11], "X"); fill(8, [3, 6, 9, 12], "k");
  } else {
    const [px, py] = l.pupil ?? [1, 1];
    if (eyes === "wide") fill(6, [4, 5, 10, 11], "w");
    put(7 + py, 4 + px, "k"); put(7 + py, 10 + px, "k");
  }
  if (l.blush) fill(9, [3, 12], "p");
  if (l.mouth === "open") { fill(10, [7, 8], "X"); fill(11, [7, 8], "k"); }
  if (l.spark) { fill(0, [6, 8], "g"); fill(1, [5, 9], "g"); put(1, 7, "G"); fill(2, [6, 8], "g"); }
  return [...g.map((r) => r.join("")), ...FEET[l.feet ?? "stand"]];
}
function runs(rs: string[]) {
  const out: { x: number; y: number; w: number; k: string }[] = [];
  rs.forEach((row, y) => {
    let x = 0;
    while (x < row.length) {
      const k = row[x];
      let w = 1;
      while (row[x + w] === k) w++;
      if (k !== ".") out.push({ x, y, w, k });
      x += w;
    }
  });
  return out;
}

/** The helper, frameless (no backdrop): just the character. */
export function HelperSprite(props: { size: number; look?: Look }) {
  const rs = () => runs(rows(props.look ?? {}));
  return (
    <svg class="helper-sprite" width={props.size} height={props.size} viewBox="0 0 16 16" shape-rendering="crispEdges" aria-hidden="true">
      <For each={rs()}>{(r) => <rect x={r.x} y={r.y} width={r.w} height={1} fill={FILL[r.k]} />}</For>
    </svg>
  );
}

const SIZE = 48;
const TAG = /\[\[(tab|point|open|chat|visit):([^\]\n]+)\]\]/g;
/** Reply text without action tags (what the chat shows). */
export const cleanTags = (t: string) => t.replace(TAG, "").replace(/\n{3,}/g, "\n\n").trim();
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

/** What the helper sees: the tab and the labelled elements on screen. */
function snapshot(): string {
  const lines = [`current tab: ${tab()}`, `tabs: ${TABS.join(", ")}`, "visible elements (data-testid: label):"];
  const seen = new Set<string>();
  for (const el of document.querySelectorAll<HTMLElement>("[data-testid]")) {
    if (el.closest(".helper, .chatwin.float")) continue;
    const id = el.dataset.testid!;
    if (seen.has(id)) continue;
    const r = el.getBoundingClientRect();
    if (!r.width || !r.height || r.bottom < 0 || r.top > innerHeight) continue;
    seen.add(id);
    const label = (el.dataset.tip || el.getAttribute("aria-label") || el.innerText || "").replace(/\s+/g, " ").trim().slice(0, 80);
    lines.push(`${id}: ${label}`);
    if (seen.size >= 160) break;
  }
  return lines.join("\n");
}

const POS_KEY = "beefmaster.helper.pos";
const pick = <T,>(xs: T[]) => xs[Math.floor(Math.random() * xs.length)];
// Hover reactions: preset, local, no model call.
type Reaction = "wave" | "hop" | "blush" | "spark" | "wiggle" | "startle" | "spin";
const REACTIONS: Reaction[] = ["wave", "hop", "blush", "spark", "wiggle", "startle", "spin"];
const LINES: Record<Reaction, string[]> = {
  wave: ["Hi!", "Hey there!", "Oh, hello."],
  hop: ["Boing!", "Hup!", "Ready when you are."],
  blush: ["Hehe, that tickles.", "Oh! You found me.", "Aw, shucks."],
  spark: ["Got a question?", "Ask me anything.", "Idea!"],
  wiggle: ["*wiggle*", "Just stretching.", "La la la."],
  startle: ["Whoa!", "Eep!", "You scared me!"],
  spin: ["Wheee!", "Look, a spin!", "Ta-da!"],
};
const DROP_LINES = ["Here's good.", "Nice spot!", "Comfy.", "I like it here."];
// While a visit runs, the bubbles show a generic chat; the real one is in the agent's chat window.
const VISIT_OPEN = ["Hey! Got a minute?", "Knock knock!", "Hi there!", "Mind if I sit?"];
const VISIT_CHAT = ["How's it going?", "Ooh, interesting.", "Mm-hm.", "Tell me more.", "Makes sense!", "Hmm, I see.", "Really?", "Nice."];
/** Autonomous visits: at most one per this long, only while the Agents tab is open. */
const VISIT_EVERY_MS = 4 * 60_000;

export function Helper() {
  const loadHome = (): { rx: number; ry: number } | null => {
    try { return JSON.parse(localStorage.getItem(POS_KEY) ?? "null"); } catch { return null; }
  };
  const [saved, setSaved] = createSignal(loadHome());
  const home = () => {
    const s = saved();
    const maxX = innerWidth - SIZE - 4, maxY = innerHeight - SIZE - 4;
    return s ? { x: clamp(s.rx * maxX, 4, maxX), y: clamp(s.ry * maxY, 40, maxY) } : { x: innerWidth - SIZE - 14, y: innerHeight - SIZE - 26 };
  };
  const [pos, setPos] = createSignal(home());
  const [dur, setDur] = createSignal(0);
  const [walking, setWalking] = createSignal(false);
  const [step, setStep] = createSignal(false);
  const [facing, setFacing] = createSignal<"left" | "right">("left");
  const [pointing, setPointing] = createSignal<"up" | "down" | null>(null);
  const [blink, setBlink] = createSignal(false);
  const [anim, setAnim] = createSignal<string>("");
  const [open, setOpen] = createSignal(false);
  const [ring, setRing] = createSignal<DOMRect | null>(null);
  const [atHome, setAtHome] = createSignal(true);
  const [dragging, setDragging] = createSignal(false);
  const [hovered, setHovered] = createSignal(false);
  const [pupil, setPupil] = createSignal<[number, number]>([1, 1]);
  const [react, setReact] = createSignal<Look>({});
  const [say, setSay] = createSignal("");
  let busyUntil = 0;
  let homeTimer: number | undefined;
  let sayTimer: number | undefined;
  let reactTimers: number[] = [];
  let lastReact = 0;
  let lastKind: Reaction | null = null;
  let hinted = false;
  const [visiting, setVisiting] = createSignal<string | null>(null);
  const [flying, setFlying] = createSignal(false);
  let lastVisit = Date.now() - VISIT_EVERY_MS + 60_000; // first one about a minute in

  const speak = (text: string, ms = 1800) => {
    setSay(text);
    clearTimeout(sayTimer);
    sayTimer = window.setTimeout(() => setSay(""), ms);
  };
  const playAnim = (name: string, ms: number) => {
    setAnim(name);
    window.setTimeout(() => setAnim((a) => (a === name ? "" : a)), ms);
  };
  const clearReact = () => { reactTimers.forEach(clearTimeout); reactTimers = []; setReact({}); };
  const later = (ms: number, f: () => void) => reactTimers.push(window.setTimeout(f, ms));

  const walkTo = async (x: number, y: number) => {
    const p = pos();
    x = clamp(x, 4, innerWidth - SIZE - 4);
    y = clamp(y, 40, innerHeight - SIZE - 4);
    const d = Math.hypot(x - p.x, y - p.y);
    if (d < 2) return;
    const secs = clamp(d / 520, 0.35, 1.6);
    setFacing(x < p.x ? "left" : "right");
    setPointing(null);
    setDur(secs);
    setWalking(true);
    setPos({ x, y });
    await sleep(secs * 1000);
    setWalking(false);
  };
  const goHome = async () => {
    setRing(null);
    setPointing(null);
    const h = home();
    await walkTo(h.x, h.y);
    setFacing("left");
    setAtHome(true);
  };
  const scheduleHome = (ms: number) => {
    clearTimeout(homeTimer);
    homeTimer = window.setTimeout(() => void goHome(), ms);
  };

  /** Walk next to an element and point at it. */
  const pointAt = async (id: string) => {
    const el = document.querySelector<HTMLElement>(`[data-testid="${CSS.escape(id.trim())}"]`);
    if (!el) return;
    el.scrollIntoView({ block: "nearest", inline: "nearest" });
    await sleep(120);
    const r = el.getBoundingClientRect();
    setAtHome(false);
    busyUntil = Date.now() + 8000;
    const below = r.bottom + SIZE + 14 < innerHeight;
    const x = r.left + Math.min(r.width, 240) / 2 - SIZE / 2;
    await walkTo(x, below ? r.bottom + 8 : r.top - SIZE - 8);
    setRing(el.getBoundingClientRect());
    setPointing(below ? "up" : "down");
    scheduleHome(7000);
  };

  /** Run the action tags of a reply, in order. */
  const act = async (text: string) => {
    for (const m of text.matchAll(TAG)) {
      const [, kind, raw] = m;
      const v = raw.trim();
      if (kind === "tab") {
        const t = TABS.find((x) => x.toLowerCase() === v.toLowerCase());
        if (t) { setTab(t); await sleep(450); }
      } else if (kind === "open" && (v === "scheduler" || v === "limiter" || v === "settings")) {
        setPopup(v);
        await sleep(350);
      } else if (kind === "chat") {
        setChatWith(v);
        await sleep(450);
      } else if (kind === "point") {
        await pointAt(v);
      } else if (kind === "visit") {
        setOpen(false);
        if (tab() !== "Agents") { setTab("Agents"); await sleep(700); }
        void visit(v);
      }
    }
  };

  /** Fly to an agent in the Hive and chat with it. The talk itself runs in the backend and lands in
   *  that agent's chat window; here the two just trade bubbles until it is done. */
  const visit = async (agent: string) => {
    if (visiting()) return;
    const box = hiveLink.locate(agent);
    if (!box) return;
    lastVisit = Date.now();
    setVisiting(agent);
    setOpen(false);
    clearReact();
    clearTimeout(homeTimer);
    setRing(null);
    setAtHome(false);
    busyUntil = Date.now() + 120_000;
    hiveLink.talk(agent, true);
    const beside = () => {
      const b = hiveLink.locate(agent);
      if (!b) return null;
      const right = b.right + SIZE + 8 < innerWidth;
      return { x: right ? b.right + 4 : b.left - SIZE - 4, y: (b.top + b.bottom) / 2 - SIZE * 0.7, faceLeft: right };
    };
    const fly = async () => {
      const p = beside();
      if (!p) return;
      setFlying(true);
      await walkTo(p.x, p.y);
      setFlying(false);
      setFacing(p.faceLeft ? "left" : "right");
    };
    await fly();
    speak(pick(VISIT_OPEN), 2200);
    let n = 0;
    const chatter = window.setInterval(() => {
      n++;
      if (n % 2 === 0) speak(pick(VISIT_CHAT), 1800);
      const p = beside(), q = pos();
      if (!p) return;
      if (Math.hypot(p.x - q.x, p.y - q.y) > 6) void fly();
    }, 1700);
    let done = "";
    try {
      const v = await call<Visit>("helper_visit", { agent });
      window.dispatchEvent(new CustomEvent("bm-chat-updated", { detail: agent }));
      done = `Nice chat with ${v.name}! It's in their chat.`;
    } catch (e) {
      done = String(e).includes("busy") ? "They're busy. Later!" : "Hmm, couldn't chat right now.";
    }
    clearInterval(chatter);
    hiveLink.talk(agent, false);
    setReact({ eyes: "happy", rightArm: true });
    speak(done, 2600);
    await sleep(1600);
    setReact({});
    setVisiting(null);
    busyUntil = 0;
    setFlying(true);
    await goHome();
    setFlying(false);
  };

  /** A preset reaction to the mouse (never a model call). */
  const reactTo = () => {
    if (dragging() || walking() || Date.now() - lastReact < 900) return;
    lastReact = Date.now();
    clearReact();
    if (!hinted) {
      hinted = true;
      setReact({ eyes: "happy", rightArm: true });
      later(900, () => setReact({}));
      speak("Click to chat. Drag to move me.", 2600);
      return;
    }
    const kind = pick(REACTIONS.filter((r) => r !== lastKind));
    lastKind = kind;
    speak(pick(LINES[kind]));
    if (kind === "wave") {
      for (let i = 0; i < 6; i++) later(i * 170, () => setReact({ eyes: "happy", rightArm: i % 2 === 0 }));
      later(6 * 170, () => setReact({}));
    } else if (kind === "hop") {
      setReact({ eyes: "happy", leftArm: true, rightArm: true });
      playAnim("hop", 450);
      later(450, () => setReact({}));
    } else if (kind === "blush") {
      setReact({ eyes: "happy", blush: true });
      playAnim("squish", 500);
      later(1400, () => setReact({}));
    } else if (kind === "spark") {
      setReact({ spark: true, eyes: "wide", rightArm: true });
      playAnim("glow", 900);
      later(900, () => setReact({}));
    } else if (kind === "wiggle") {
      setReact({ eyes: "happy" });
      playAnim("wiggle", 700);
      later(700, () => setReact({}));
    } else if (kind === "startle") {
      setReact({ eyes: "wide", mouth: "open", leftArm: true, rightArm: true });
      playAnim("startle", 380);
      later(700, () => setReact({}));
    } else {
      setReact({ eyes: "happy", leftArm: true });
      playAnim("spin", 600);
      later(600, () => setReact({}));
    }
  };

  // Drag: press and move past a few pixels; a short press without moving is a click.
  let press: { x: number; y: number; ox: number; oy: number; id: number } | null = null;
  let moved = false;
  const onDown = (e: PointerEvent) => {
    if (e.button !== 0) return;
    const p = pos();
    press = { x: e.clientX, y: e.clientY, ox: e.clientX - p.x, oy: e.clientY - p.y, id: e.pointerId };
    moved = false;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  };
  const onMove = (e: PointerEvent) => {
    if (!press || e.pointerId !== press.id) return;
    if (!moved && Math.hypot(e.clientX - press.x, e.clientY - press.y) < 5) return;
    if (!moved) {
      moved = true;
      clearReact();
      clearTimeout(homeTimer);
      setRing(null);
      setPointing(null);
      setDragging(true);
      setDur(0);
      speak(pick(["Wheee!", "Up we go!", "Whoa, flying!"]), 1400);
    }
    const x = clamp(e.clientX - press.ox, 4, innerWidth - SIZE - 4);
    const y = clamp(e.clientY - press.oy, 40, innerHeight - SIZE - 4);
    setFacing(x < pos().x ? "left" : x > pos().x ? "right" : facing());
    setPos({ x, y });
  };
  const onUp = (e: PointerEvent) => {
    if (!press || e.pointerId !== press.id) return;
    press = null;
    if (!moved) { toggle(); return; }
    setDragging(false);
    // Dropped on an agent in the Hive: go chat with it.
    const target = hiveLink.hit(e.clientX, e.clientY);
    if (target) { void visit(target); return; }
    const p = pos();
    const s = { rx: p.x / Math.max(1, innerWidth - SIZE - 4), ry: p.y / Math.max(1, innerHeight - SIZE - 4) };
    setSaved(s);
    try { localStorage.setItem(POS_KEY, JSON.stringify(s)); } catch { /* private mode */ }
    setAtHome(true);
    setFacing("left");
    playAnim("squish", 420);
    speak(pick(DROP_LINES));
  };

  // Eyes follow the cursor when it is near.
  const onPointer = (e: PointerEvent) => {
    const p = pos();
    const dx = e.clientX - (p.x + SIZE / 2), dy = e.clientY - (p.y + SIZE / 2);
    if (Math.hypot(dx, dy) > 420) { setPupil([1, 1]); return; }
    let px = dx < -8 ? 0 : dx > 8 ? 1 : 1;
    if (facing() === "right") px = 1 - px; // the sprite is mirrored
    setPupil([px, dy < -8 ? 0 : 1]);
  };

  // Feet while walking, blinks while still.
  const stepT = setInterval(() => walking() && setStep((s) => !s), 140);
  const blinkT = setInterval(() => { if (!walking() && !dragging()) { setBlink(true); setTimeout(() => setBlink(false), 140); } }, 3800);
  // Now and then, when idle at home, wander a little and come back.
  const wanderT = setInterval(() => {
    if (open() || !atHome() || dragging() || hovered() || Date.now() < busyUntil || document.hidden) return;
    setAtHome(false);
    const h = home();
    const dir = h.x > innerWidth / 2 ? -1 : 1;
    void walkTo(h.x + dir * (60 + Math.random() * 140), h.y).then(() => scheduleHome(2500));
  }, 41000);
  // Now and then, while the Agents tab is open and the setting allows, visit someone.
  const visitT = setInterval(() => {
    if (visiting() || open() || !atHome() || dragging() || hovered() || document.hidden || tab() !== "Agents") return;
    if (Date.now() - lastVisit < VISIT_EVERY_MS || Date.now() < busyUntil) return;
    const crew = hiveLink.agents();
    if (!crew.length) return;
    lastVisit = Date.now();
    void call<HelperSettings>("helper_settings").then((h) => { if (h.visits && tab() === "Agents") void visit(pick(crew).id); }, () => {});
  }, 15_000);
  // It reacts when you move around the app.
  createEffect(on(tab, () => playAnim("hop", 450), { defer: true }));
  onMount(() => {
    const onResize = () => { if (atHome()) { setDur(0); setPos(home()); } setRing(null); };
    window.addEventListener("resize", onResize);
    window.addEventListener("pointermove", onPointer);
    onCleanup(() => { window.removeEventListener("resize", onResize); window.removeEventListener("pointermove", onPointer); });
  });
  onCleanup(() => { clearInterval(stepT); clearInterval(blinkT); clearInterval(wanderT); clearInterval(visitT); const v = visiting(); if (v) hiveLink.talk(v, false); clearTimeout(homeTimer); clearTimeout(sayTimer); reactTimers.forEach(clearTimeout); });

  const look = (): Look => {
    const r = react();
    const feet: Feet = dragging() || flying() ? "dangle" : walking() ? (step() ? "stepA" : "stepB") : "stand";
    if (dragging()) return { feet, leftArm: true, rightArm: true, eyes: "happy", mouth: "open" };
    if (flying()) return { feet, leftArm: true, rightArm: true, eyes: "happy", spark: true, pupil: pupil() };
    return {
      feet,
      leftArm: r.leftArm,
      rightArm: r.rightArm || !!pointing(),
      eyes: blink() && !r.eyes ? "blink" : (r.eyes ?? "open"),
      pupil: pupil(),
      blush: r.blush || hovered(),
      spark: r.spark,
      mouth: r.mouth,
    };
  };
  const toggle = () => {
    const next = !open();
    setOpen(next);
    if (next && !atHome()) void goHome();
  };
  const onLeft = () => pos().x < innerWidth / 2;

  return (
    <>
      <Show when={ring()}>
        {(r) => <div class="helper-ring" data-testid="helper-ring" style={{ left: `${r().left - 4}px`, top: `${r().top - 4}px`, width: `${r().width + 8}px`, height: `${r().height + 8}px` }} />}
      </Show>
      <div
        class="helper"
        classList={{ flip: facing() === "right", open: open(), dragging: dragging(), flying: flying(), visiting: !!visiting(), [anim()]: !!anim() }}
        data-visiting={visiting() ?? undefined}
        style={{ left: `${pos().x}px`, top: `${pos().y}px`, "transition-duration": `${dur()}s` }}
        role="button"
        tabindex="0"
        aria-label="Claude, your helper. Click to chat, drag to move."
        data-testid="helper"
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
        onPointerCancel={() => { press = null; setDragging(false); }}
        onPointerEnter={() => { setHovered(true); reactTo(); }}
        onPointerLeave={() => setHovered(false)}
        onKeyDown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); toggle(); } }}
      >
        <Show when={say()}>
          <span class="helper-say" classList={{ left: onLeft(), below: pos().y < 90 }} data-testid="helper-say">{say()}</span>
        </Show>
        <Show when={pointing()}>{(d) => <span class={`helper-arrow ${d()}`} />}</Show>
        <span class="helper-body"><HelperSprite size={SIZE} look={look()} /></span>
      </div>
      <Show when={open()}>
        <ChatWindow
          agent="helper"
          floating
          onClose={() => setOpen(false)}
          extra={() => ({ ui: snapshot() })}
          clean={cleanTags}
          onReply={(t) => void act(t)}
          avatar={(n) => <HelperSprite size={n} />}
          intro={
            <>
              <p>Hi, I'm Claude. Ask me where things are or what something means, or ask me to do something in the app.</p>
              <p class="dim">I can switch tabs, open popups and point at things. I'd rather not change code.</p>
            </>
          }
        />
      </Show>
    </>
  );
}
