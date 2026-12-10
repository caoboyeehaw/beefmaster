// UI sounds. Defaults ship in public/sounds/<name>.mp3; an MP3 with the same name in the app's
// sounds folder (System tab) replaces one, read through `sound_data` as base64. Played with Web
// Audio from decoded buffers, so the Tauri CSP (no media-src data:) never matters. Never throws:
// blocked audio or a bad file just means silence.
import { createEffect, createRoot, on } from "solid-js";
import { call, callListeners } from "./backend";
import type { SoundsInfo } from "./bindings/SoundsInfo";
import { settings } from "./settings";
import { chatWith, popup, tab } from "./store";

/** Keep in step with SOUND_NAMES in crates/bm-app/src/sounds.rs. */
export const SOUND_NAMES = ["hover", "click", "tab", "toggle", "open", "close", "success", "error", "notify"] as const;
export type SoundName = (typeof SOUND_NAMES)[number];

export const SOUND_LABELS: Record<SoundName, string> = {
  hover: "Hover over a control",
  click: "Click",
  tab: "Tab switch",
  toggle: "Checkbox / toggle",
  open: "Popup opens",
  close: "Popup closes",
  success: "Success (order filled, saved)",
  error: "Error (order rejected, failed)",
  notify: "Notification (chat reply)",
};

type Group = "soundHover" | "soundUi" | "soundAlerts";
const GROUP: Record<SoundName, Group> = {
  hover: "soundHover", click: "soundUi", tab: "soundUi", toggle: "soundUi", open: "soundUi", close: "soundUi",
  success: "soundAlerts", error: "soundAlerts", notify: "soundAlerts",
};

let ctx: AudioContext | null = null;
const buffers = new Map<SoundName, AudioBuffer>();
let loading: Promise<void> | null = null;

let decoder: BaseAudioContext | null = null;

/** The playing context exists only after a user gesture (autoplay policy); until then, silence. */
function wake() {
  try {
    ctx ??= new AudioContext();
    if (ctx.state === "suspended") void ctx.resume().catch(() => {});
  } catch { /* no Web Audio */ }
}

/** Decoding needs no gesture: an offline context's buffers play in the live one. */
function decode(bytes: ArrayBuffer): Promise<AudioBuffer> {
  decoder ??= new OfflineAudioContext(1, 1, 44100);
  return decoder.decodeAudioData(bytes);
}

function fromBase64(b64: string): ArrayBuffer {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out.buffer;
}

async function loadOne(name: SoundName, custom: boolean) {
  try {
    let bytes: ArrayBuffer | null = null;
    if (custom) {
      const r = await call<{ base64: string | null }>("sound_data", { name });
      if (r.base64) bytes = fromBase64(r.base64);
    }
    bytes ??= await (await fetch(`${import.meta.env.BASE_URL}sounds/${name}.mp3`)).arrayBuffer();
    buffers.set(name, await decode(bytes));
  } catch {
    // An undecodable custom file falls back to the default; a missing default stays silent.
    if (custom) await loadOne(name, false);
  }
}

/** (Re)load every sound: the user's custom files where present, else the defaults. */
export function reloadSounds(info?: SoundsInfo): Promise<void> {
  loading = (async () => {
    let custom = new Set<string>();
    try {
      const i = info ?? (await call<SoundsInfo>("sounds"));
      custom = new Set(i.sounds.filter((s) => s.custom).map((s) => s.name));
    } catch { /* backend offline: defaults only */ }
    await Promise.all(SOUND_NAMES.map((n) => loadOne(n, custom.has(n))));
  })();
  return loading;
}

const lastAt = new Map<SoundName, number>();
let lastAny = 0;

/** Play a sound at the user's levels. Hover is throttled; the same sound never stacks within 40 ms. */
export function play(name: SoundName) {
  try {
    const s = settings();
    const vol = s.soundMute ? 0 : s.soundVolume * s[GROUP[name]];
    if (vol <= 0.001) return;
    const now = performance.now();
    if (now - (lastAt.get(name) ?? -1e9) < (name === "hover" ? 60 : 40)) return;
    lastAt.set(name, now);
    lastAny = now;
    const ac = ctx;
    const buf = buffers.get(name);
    if (!buf && !loading) void reloadSounds();
    if (!ac || ac.state === "closed" || !buf) return;
    const src = ac.createBufferSource();
    const gain = ac.createGain();
    gain.gain.value = vol;
    src.buffer = buf;
    src.connect(gain).connect(ac.destination);
    src.start();
  } catch { /* audio blocked: stay silent */ }
}

// Controls that make sounds. Text inputs and plain containers do not.
const INTERACTIVE = [
  "button", "a[href]", "select", "summary", "label:has(input[type=checkbox])", "input[type=checkbox]", "input[type=radio]",
  "[role=button]", "[role=tab]", "[role=menuitem]", "[role=option]", ".btn", ".card", ".pool", "[data-sound]",
].join(",");

function control(t: EventTarget | null): Element | null {
  const el = t instanceof Element ? t.closest(INTERACTIVE) : null;
  if (!el || el.getAttribute("data-sound") === "off" || el.matches(":disabled, [aria-disabled=true]")) return null;
  return el;
}

let hovered: Element | null = null;
function onOver(e: PointerEvent) {
  if (e.pointerType === "touch") return;
  const el = control(e.target);
  if (el === hovered) return;
  hovered = el;
  if (el) play("hover");
}

function onClick(e: MouseEvent) {
  const el = control(e.target);
  if (!el) return;
  // A label click re-dispatches to its checkbox: sound once, on the input.
  if (el.matches("label")) return;
  const toggle = el.matches("input[type=checkbox], input[type=radio]");
  const mark = lastAny;
  // Let tab/popup/result sounds fired by this click win: no click under them.
  setTimeout(() => { if (lastAny === mark) play(toggle ? "toggle" : "click"); }, 0);
}

// Commands whose result is worth a sound.
const CALL_SOUNDS: Record<string, (out: unknown) => SoundName | null> = {
  submit_order: (o) => ((o as { status?: string })?.status === "filled" ? "success" : "error"),
  agent_chat_send: () => "notify",
  save_blend: () => "success",
  rebalance_pool: () => "success",
};

let installed = false;
/** Delegated hover/click listeners plus tab, popup and command sounds. Call once at startup. */
export function installSounds() {
  if (installed || typeof window === "undefined") return;
  installed = true;
  document.addEventListener("pointerover", onOver, { passive: true });
  document.addEventListener("click", onClick, { capture: true, passive: true });
  // Start (or resume) the playing context on a gesture, as the autoplay policy wants.
  window.addEventListener("pointerdown", wake, { capture: true, passive: true });
  window.addEventListener("keydown", wake, { capture: true, passive: true });
  callListeners.push((cmd, out, err) => {
    const f = CALL_SOUNDS[cmd];
    if (f) play(err ? "error" : (f(out) ?? "click"));
  });
  createRoot(() => {
    createEffect(on(tab, () => play("tab"), { defer: true }));
    createEffect(on(popup, (p) => play(p ? "open" : "close"), { defer: true }));
    createEffect(on(() => !!chatWith(), (open) => play(open ? "open" : "close"), { defer: true }));
  });
  void reloadSounds();
}
