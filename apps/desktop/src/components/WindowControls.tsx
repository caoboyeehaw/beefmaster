// Minimize / maximize / close for the frameless desktop window (the top bar is the title bar).
// Rendered only inside Tauri; the browser preview keeps its own chrome.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { createSignal, onCleanup, onMount } from "solid-js";

export function WindowControls() {
  const win = getCurrentWindow();
  const [maxed, setMaxed] = createSignal(false);
  onMount(async () => {
    setMaxed(await win.isMaximized());
    const un = await win.onResized(async () => setMaxed(await win.isMaximized()));
    onCleanup(un);
  });
  return (
    <div class="winctls" data-testid="window-controls">
      <button class="winctl" title="Minimize" onClick={() => void win.minimize()}>
        <svg viewBox="0 0 14 14"><path d="M2 7h10" /></svg>
      </button>
      <button class="winctl" title={maxed() ? "Restore" : "Maximize"} onClick={() => void win.toggleMaximize()}>
        {maxed()
          ? <svg viewBox="0 0 14 14"><path d="M2.5 4.5h7v7h-7zM4.5 4.5v-2h7v7h-2" /></svg>
          : <svg viewBox="0 0 14 14"><path d="M2.5 2.5h9v9h-9z" /></svg>}
      </button>
      <button class="winctl close" title="Close" onClick={() => void win.close()}>
        <svg viewBox="0 0 14 14"><path d="M2.5 2.5l9 9M11.5 2.5l-9 9" /></svg>
      </button>
    </div>
  );
}
