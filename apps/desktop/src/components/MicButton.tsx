// Speech to text for one text field (lib/speech.ts): put <MicButton /> right after the input or
// textarea it serves (or pass `for`). Click to start and stop (or hold, in push-to-talk mode),
// Esc cancels; the text goes in at the cursor. Transcription runs on this computer.
import { Show, onMount } from "solid-js";
import { settings } from "../lib/settings";
import {
  type Field, SHORTCUT, cancelDictation, elapsed, isTextField, level, modelReady, openSpeechSettings, owner, phase, speechError,
  startDictation, stopDictation, toggleDictation,
} from "../lib/speech";

const MicIcon = () => (
  <svg viewBox="0 0 14 14"><rect x="5" y="1.5" width="4" height="7" /><path d="M3 6.5v.5a4 4 0 0 0 8 0v-.5M7 11v2M5 13h4" /></svg>
);
const Spinner = () => (
  <svg viewBox="0 0 14 14"><path d="M7 1.5a5.5 5.5 0 1 1-5.5 5.5" /></svg>
);

export function MicButton(props: { for?: () => Field | undefined; symbol?: boolean; testid?: string }) {
  let btn!: HTMLButtonElement;
  let found: Field | undefined;
  const target = () => props.for?.() ?? found;
  onMount(() => {
    if (!props.for) {
      let el = btn.previousElementSibling;
      while (el && !isTextField(el)) el = el.previousElementSibling;
      found = (el ?? btn.parentElement?.querySelector("input, textarea")) as Field | undefined;
    }
    const t = target();
    if (t && props.symbol) t.dataset.speech = "symbol";
  });
  const how = () => (props.symbol ? "symbol" : "append");
  const mine = () => owner() !== null && owner() === target();
  const state = () => (mine() ? phase() : "idle");
  const err = () => {
    const e = speechError();
    return e && e.field === target() ? e.text : "";
  };
  const hold = () => settings().speechMode === "hold";
  const tip = () => {
    if (!modelReady()) return "Speech to text: download a model first (click for Settings > Speech)";
    if (state() === "recording") return `Listening, ${Math.floor(elapsed())} s. ${hold() ? "Release" : "Click"} to transcribe, Esc cancels.`;
    if (state() === "transcribing") return "Transcribing on this computer…";
    if (err()) return err();
    return `${hold() ? "Hold to dictate" : "Dictate"} (${SHORTCUT}). Speech is transcribed on this computer.`;
  };
  const click = (e: MouseEvent) => {
    if (!modelReady()) { openSpeechSettings(); return; }
    const t = target();
    if (!t) return;
    // Push-to-talk: the pointer handlers did the work; a keyboard press still toggles.
    if (hold() && e.detail > 0) return;
    toggleDictation(t, how());
  };
  const down = (e: PointerEvent) => {
    const t = target();
    if (!hold() || !modelReady() || !t || e.button !== 0) return;
    btn.setPointerCapture(e.pointerId);
    void startDictation(t, how());
  };
  const up = () => {
    if (!hold() || !mine()) return;
    if (phase() === "starting") cancelDictation();
    else void stopDictation();
  };
  return (
    <button
      ref={btn}
      type="button"
      class="mic-btn"
      classList={{ off: !modelReady(), rec: state() === "recording" || state() === "starting", busy: state() === "transcribing", err: !!err() }}
      data-tip={tip()}
      aria-label={tip()}
      aria-pressed={state() === "recording"}
      data-testid={props.testid ?? "mic"}
      // Keep the focus (and the cursor) in the field.
      onMouseDown={(e) => e.preventDefault()}
      onPointerDown={down}
      onPointerUp={up}
      onClick={click}
    >
      <Show when={state() === "transcribing"} fallback={<MicIcon />}><Spinner /></Show>
      <Show when={state() === "recording"}><i class="mic-level" style={{ width: `${Math.round(level() * 100)}%` }} /></Show>
    </button>
  );
}

/** App-wide strip while dictating, also for fields without a mic button (Ctrl+Shift+Space). */
export function DictationHud() {
  const e = () => speechError()?.text;
  return (
    <Show when={phase() !== "idle" || e()}>
      <div class="dictation" classList={{ err: phase() === "idle" }} role="status" data-testid="dictation-hud">
        <Show when={phase() !== "idle"} fallback={<span>{e()}</span>}>
          <span class="dot" classList={{ busy: phase() === "transcribing" }} />
          <span>{phase() === "transcribing" ? "Transcribing…" : phase() === "starting" ? "Starting microphone…" : `Listening ${Math.floor(elapsed())} s`}</span>
          <Show when={phase() === "recording"}><span class="meter"><i style={{ width: `${Math.round(level() * 100)}%` }} /></span></Show>
          <span class="dim">{phase() === "recording" ? `${settings().speechMode === "hold" ? "release" : SHORTCUT} to finish · Esc cancels` : ""}</span>
        </Show>
      </div>
    </Show>
  );
}
