// Drawing state shared by the toolbar (Charts tab) and the canvas (ChartView). One chart exists
// at a time, so module-level signals are enough; drawings persist per symbol in localStorage.
import { createSignal } from "solid-js";
import { loadDrawings, saveDrawings } from "./drawings";
import type { DrawKind, Drawing } from "./model";

export const [tool, setTool] = createSignal<DrawKind | "cursor">("cursor");
export const [drawings, setDrawingsRaw] = createSignal<Drawing[]>([]);
export const [selected, setSelected] = createSignal<string | null>(null);

let current = "";

/** Switch to a symbol's saved drawings. */
export function loadFor(symbol: string) {
  current = symbol;
  setDrawingsRaw(loadDrawings(symbol));
  setSelected(null);
}

export function updateDrawings(fn: (d: Drawing[]) => Drawing[]) {
  const next = fn(drawings());
  setDrawingsRaw(next);
  saveDrawings(current, next);
}

export function deleteSelected() {
  const id = selected();
  if (id) { updateDrawings((d) => d.filter((x) => x.id !== id)); setSelected(null); }
}

export function clearDrawings() {
  updateDrawings(() => []);
  setSelected(null);
}
