// Speech to text. The microphone is captured here (getUserMedia into a 16 kHz AudioContext and
// public/mic-worklet.js); the samples go to Rust (`speech_transcribe`, bm-speech: Parakeet on
// ONNX Runtime) and the text comes back. Audio never leaves the machine. One dictation at a
// time, app-wide: a MicButton, or Ctrl+Shift+Space in any text field.
import { createSignal } from "solid-js";
import { call } from "./backend";
import type { SpeechStatus } from "./bindings/SpeechStatus";
import type { Transcript } from "./bindings/Transcript";
import { settings } from "./settings";
import { setPopup } from "./store";

export type Field = HTMLInputElement | HTMLTextAreaElement;
/** `append` inserts at the cursor; `symbol` replaces the value with a cleaned-up ticker. */
export type InsertMode = "append" | "symbol";
export type Phase = "idle" | "starting" | "recording" | "transcribing";

/** Recording stops by itself here (keeps the request under bm-server's 4 MB body limit). */
export const MAX_SECONDS = 90;
export const SHORTCUT = "Ctrl+Shift+Space";
const RATE = 16_000;

const [status, setStatus] = createSignal<SpeechStatus | null>(null);
export const speechStatus = status;
export async function refreshSpeech(): Promise<SpeechStatus | null> {
  try { setStatus(await call<SpeechStatus>("speech_status")); } catch { /* offline: keep the last */ }
  return status();
}
export const setSpeechStatus = setStatus;
export const speechModel = () => settings().speechModel;
export const modelReady = () => !!status()?.models.find((m) => m.id === speechModel())?.downloaded;

// Settings > Speech, opened from a mic button.
let pendingSection: string | null = null;
export function openSpeechSettings() {
  pendingSection = "Speech";
  setPopup("settings");
}
export function takeSettingsSection(): string | null {
  const s = pendingSection;
  pendingSection = null;
  return s;
}

const [phase, setPhase] = createSignal<Phase>("idle");
const [owner, setOwner] = createSignal<Field | null>(null);
const [level, setLevel] = createSignal(0);
const [elapsed, setElapsed] = createSignal(0);
const [error, setError] = createSignal<{ field: Field | null; text: string } | null>(null);
const [lastMs, setLastMs] = createSignal<number | null>(null);
export { phase, owner, level, elapsed, error as speechError, lastMs };

interface Capture { stream: MediaStream; ctx: AudioContext; node: AudioWorkletNode; chunks: Float32Array[]; samples: number; timer: number }
let cap: Capture | null = null;
let mode: InsertMode = "append";
/** Bumped by cancel: a late result of an older dictation is dropped. */
let run = 0;
let errTimer = 0;

function fail(field: Field | null, text: string) {
  setError({ field, text });
  clearTimeout(errTimer);
  errTimer = window.setTimeout(() => setError(null), 6000);
}

function micError(e: unknown): string {
  const name = (e as { name?: string })?.name;
  if (name === "NotAllowedError" || name === "SecurityError") return "Microphone blocked: allow it for Beefmaster (Windows Settings > Privacy > Microphone)";
  if (name === "NotFoundError") return "No microphone found";
  if (name === "NotReadableError") return "The microphone is in use by another app";
  return `Microphone: ${String((e as Error)?.message ?? e)}`;
}

function stopCapture() {
  const c = cap;
  cap = null;
  if (!c) return null;
  clearInterval(c.timer);
  c.node.port.onmessage = null;
  c.stream.getTracks().forEach((t) => t.stop());
  void c.ctx.close();
  setLevel(0);
  return c;
}

/** Starts listening; the text goes into `field` when dictation stops. */
export async function startDictation(field: Field, how: InsertMode = "append") {
  if (phase() !== "idle") return;
  setError(null);
  if (!modelReady()) await refreshSpeech();
  if (!modelReady()) {
    fail(field, "No speech model yet: download one in Settings > Speech");
    return;
  }
  const id = ++run;
  mode = how;
  setOwner(field);
  setPhase("starting");
  setElapsed(0);
  // Load the model while the user talks, so stopping transcribes at once.
  void call("speech_prepare", { model: speechModel() }).catch(() => undefined);
  let stream: MediaStream | null = null;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true, autoGainControl: true } });
    let ctx: AudioContext;
    try { ctx = new AudioContext({ sampleRate: RATE }); } catch { ctx = new AudioContext(); }
    await ctx.audioWorklet.addModule(new URL("mic-worklet.js", document.baseURI).href);
    if (id !== run) { stream.getTracks().forEach((t) => t.stop()); void ctx.close(); return; }
    const node = new AudioWorkletNode(ctx, "bm-mic", { numberOfInputs: 1, numberOfOutputs: 0 });
    const c: Capture = { stream, ctx, node, chunks: [], samples: 0, timer: 0 };
    let shown = 0;
    let n = 0;
    node.port.onmessage = (e: MessageEvent<Float32Array>) => {
      c.chunks.push(e.data);
      c.samples += e.data.length;
      let sum = 0;
      for (const v of e.data) sum += v * v;
      // Speech sits around -30 dBFS: scale so normal talking fills most of the meter.
      shown = Math.max(Math.min(1, Math.sqrt(sum / e.data.length) * 8), shown * 0.9);
      if (++n % 4 === 0) setLevel(shown);
    };
    ctx.createMediaStreamSource(stream).connect(node);
    c.timer = window.setInterval(() => {
      const secs = c.samples / ctx.sampleRate;
      setElapsed(secs);
      if (secs >= MAX_SECONDS) void stopDictation();
    }, 200);
    cap = c;
    setPhase("recording");
  } catch (e) {
    stream?.getTracks().forEach((t) => t.stop());
    stopCapture();
    if (id === run) { setPhase("idle"); setOwner(null); fail(field, micError(e)); }
  }
}

/** Stops listening and transcribes. */
export async function stopDictation() {
  if (phase() === "starting") { cancelDictation(); return; }
  if (phase() !== "recording") return;
  const c = stopCapture();
  const field = owner();
  const id = run;
  if (!c || !field || c.samples / c.ctx.sampleRate < 0.3) {
    setPhase("idle");
    setOwner(null);
    return;
  }
  setPhase("transcribing");
  try {
    const t = await call<Transcript>("speech_transcribe", { model: speechModel(), pcm16: pcm16(c.chunks, c.samples), sample_rate: c.ctx.sampleRate });
    if (id !== run) return;
    setLastMs(t.load_ms + t.transcribe_ms);
    insert(field, t.text, mode);
  } catch (e) {
    if (id === run) fail(field, String((e as Error)?.message ?? e));
  }
  if (id === run) { setPhase("idle"); setOwner(null); }
}

/** Drops the recording (Esc). */
export function cancelDictation() {
  if (phase() === "idle") return;
  run++;
  stopCapture();
  setPhase("idle");
  setOwner(null);
}

export function toggleDictation(field: Field, how: InsertMode = "append") {
  if (phase() === "idle") void startDictation(field, how);
  else if (owner() === field || phase() === "recording") void stopDictation();
}

/** Float blocks to base64 little-endian 16-bit PCM. */
export function pcm16(chunks: Float32Array[], total: number): string {
  const bytes = new Uint8Array(total * 2);
  const view = new DataView(bytes.buffer);
  let o = 0;
  for (const ch of chunks)
    for (const v of ch) {
      const s = Math.max(-1, Math.min(1, v));
      view.setInt16(o, s < 0 ? s * 0x8000 : s * 0x7fff, true);
      o += 2;
    }
  let bin = "";
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(bin);
}

/** Puts dictated text into a field the way typing would, so Solid's onInput sees it. */
export function insert(field: Field, raw: string, how: InsertMode) {
  let text = raw.trim();
  if (!text || !field.isConnected) return;
  if (how === "symbol") {
    field.value = text.toUpperCase().replace(/[^A-Z0-9.^=]/g, "").replace(/\.+$/, "");
  } else {
    // A one-line box is a search or a name: no sentence-final period.
    if (field instanceof HTMLInputElement) text = text.replace(/[.!?]+$/, "");
    const start = field.selectionStart ?? field.value.length;
    const end = field.selectionEnd ?? start;
    const before = field.value.slice(0, start);
    const after = field.value.slice(end);
    if (before && !/\s$/.test(before)) text = ` ${text}`;
    if (after && !/^\s/.test(after)) text = `${text} `;
    field.setRangeText(text, start, end, "end");
  }
  field.dispatchEvent(new Event("input", { bubbles: true }));
  field.focus();
}

/** A text field dictation can go into. */
export function isTextField(el: Element | null): el is Field {
  if (el instanceof HTMLTextAreaElement) return !el.readOnly && !el.disabled;
  if (el instanceof HTMLInputElement) return ["text", "search", ""].includes(el.type) && !el.readOnly && !el.disabled;
  return false;
}

/** Esc cancels; Ctrl+Shift+Space dictates into the focused field (held in push-to-talk mode). */
export function installSpeech() {
  void refreshSpeech();
  let byKey = false;
  const down = (e: KeyboardEvent) => {
    if (e.key === "Escape" && phase() !== "idle") {
      // Before the chat window's own Esc handler: Esc stops dictation, not the window.
      e.preventDefault();
      e.stopImmediatePropagation();
      cancelDictation();
      return;
    }
    if (e.code !== "Space" || !e.ctrlKey || !e.shiftKey) return;
    e.preventDefault();
    if (e.repeat) return;
    const el = document.activeElement;
    if (phase() === "idle") {
      if (!isTextField(el)) return;
      byKey = true;
      void startDictation(el, el.dataset.speech === "symbol" ? "symbol" : "append");
    } else if (settings().speechMode !== "hold") {
      void stopDictation();
    }
  };
  const up = (e: KeyboardEvent) => {
    if (byKey && settings().speechMode === "hold" && (e.code === "Space" || e.key === "Control" || e.key === "Shift")) {
      byKey = false;
      void stopDictation();
    }
  };
  window.addEventListener("keydown", down, true);
  window.addEventListener("keyup", up, true);
}
