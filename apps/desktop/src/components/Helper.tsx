// The helper: a small pixel buddy in Claude orange that lives in the bottom-right corner.
// Click it to chat (Sonnet at medium effort by default, Settings > Helper). It walks over to
// things and points at them, and runs the action tags its replies carry ([[tab:..]],
// [[point:..]], [[open:..]], [[chat:..]]). It never places orders.
import { For, Show, createEffect, createSignal, on, onCleanup, onMount } from "solid-js";
import { TABS, setChatWith, setPopup, setTab, tab } from "../lib/store";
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
  "..XXwkXXXXwkXX..",
  ".aXXXXXXXXXXXXa.",
  ".aXpXXXkkXXXpXa.",
  "..XXXXXXXXXXXX..",
  "...aXXXXXXXXa...",
  "....aaXXXXaa....",
];
const FEET = { stand: ["....XX....XX....", "....aa....aa...."], stepA: ["...XX......XX...", "...aa......aa..."], stepB: [".....XX..XX.....", ".....aa..aa....."] };
const BLINK: Record<number, string> = { 7: "..XXXXXXXXXXXX..", 8: "..XXkkXXXXkkXX.." };
// Pointing: the right arm goes up.
const POINT: Record<number, string> = { 6: "..XXXXXXXXXXXXa.", 7: "..XXwwXXXXwwXXa.", 9: ".aXXXXXXXXXXXX..", 10: ".aXpXXXkkXXXpX.." };
const FILL: Record<string, string> = { X: "var(--helper-body)", a: "var(--helper-shade)", w: "var(--helper-eye)", k: "var(--helper-ink)", p: "var(--helper-cheek)", g: "var(--gold)" };

type Pose = "stand" | "stepA" | "stepB" | "point";
function rows(pose: Pose, blink: boolean): string[] {
  const r = BODY.map((row, i) => (pose === "point" && POINT[i]) || (blink && BLINK[i]) || row);
  return [...r, ...FEET[pose === "point" ? "stand" : pose]];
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

export function HelperSprite(props: { size: number; pose?: Pose; blink?: boolean }) {
  const rs = () => runs(rows(props.pose ?? "stand", !!props.blink));
  return (
    <svg class="sprite" width={props.size} height={props.size} viewBox="0 0 16 16" shape-rendering="crispEdges" aria-hidden="true">
      <For each={rs()}>{(r) => <rect x={r.x} y={r.y} width={r.w} height={1} fill={FILL[r.k]} />}</For>
    </svg>
  );
}

const SIZE = 48;
const TAG = /\[\[(tab|point|open|chat):([^\]\n]+)\]\]/g;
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

export function Helper() {
  const home = () => ({ x: innerWidth - SIZE - 14, y: innerHeight - SIZE - 26 });
  const [pos, setPos] = createSignal(home());
  const [dur, setDur] = createSignal(0);
  const [walking, setWalking] = createSignal(false);
  const [step, setStep] = createSignal(false);
  const [facing, setFacing] = createSignal<"left" | "right">("left");
  const [pointing, setPointing] = createSignal<"up" | "down" | null>(null);
  const [blink, setBlink] = createSignal(false);
  const [hop, setHop] = createSignal(false);
  const [open, setOpen] = createSignal(false);
  const [ring, setRing] = createSignal<DOMRect | null>(null);
  const [atHome, setAtHome] = createSignal(true);
  let busyUntil = 0;
  let homeTimer: number | undefined;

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
      } else if (kind === "open" && (v === "scheduler" || v === "settings")) {
        setPopup(v);
        await sleep(350);
      } else if (kind === "chat") {
        setTab("Agents");
        setChatWith(v);
        await sleep(450);
      } else if (kind === "point") {
        await pointAt(v);
      }
    }
  };

  // Feet while walking, blinks while still.
  const stepT = setInterval(() => walking() && setStep((s) => !s), 140);
  const blinkT = setInterval(() => { if (!walking()) { setBlink(true); setTimeout(() => setBlink(false), 140); } }, 3800);
  // Now and then, when idle at home, wander a little along the bottom and come back.
  const wanderT = setInterval(() => {
    if (open() || !atHome() || Date.now() < busyUntil || document.hidden) return;
    setAtHome(false);
    const h = home();
    void walkTo(h.x - 60 - Math.random() * 140, h.y).then(() => scheduleHome(2500));
  }, 41000);
  // It reacts when you move around the app.
  createEffect(on(tab, () => { setHop(true); setTimeout(() => setHop(false), 450); }, { defer: true }));
  onMount(() => {
    const onResize = () => { if (atHome()) { setDur(0); setPos(home()); } setRing(null); };
    window.addEventListener("resize", onResize);
    onCleanup(() => window.removeEventListener("resize", onResize));
  });
  onCleanup(() => { clearInterval(stepT); clearInterval(blinkT); clearInterval(wanderT); clearTimeout(homeTimer); });

  const pose = (): Pose => (pointing() ? "point" : walking() ? (step() ? "stepA" : "stepB") : "stand");
  const toggle = () => {
    const next = !open();
    setOpen(next);
    if (next && !atHome()) void goHome();
  };

  return (
    <>
      <Show when={ring()}>
        {(r) => <div class="helper-ring" data-testid="helper-ring" style={{ left: `${r().left - 4}px`, top: `${r().top - 4}px`, width: `${r().width + 8}px`, height: `${r().height + 8}px` }} />}
      </Show>
      <button
        class="helper"
        classList={{ hop: hop(), flip: facing() === "right", open: open() }}
        style={{ left: `${pos().x}px`, top: `${pos().y}px`, "transition-duration": `${dur()}s` }}
        onClick={toggle}
        data-testid="helper"
        data-tip={open() ? "Close the helper's chat" : "Claude, your helper: ask about anything in the app"}
        aria-label="Helper"
      >
        <Show when={pointing()}>{(d) => <span class={`helper-arrow ${d()}`} />}</Show>
        <HelperSprite size={SIZE} pose={pose()} blink={blink()} />
      </button>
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
