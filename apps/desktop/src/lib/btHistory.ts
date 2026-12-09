// The last few backtest runs, kept for the Compare view (memory only: results are large).
import { createSignal } from "solid-js";
import type { BacktestResult } from "./types";

export interface SavedRun { id: number; label: string; result: BacktestResult }

const KEEP = 6;
let next = 1;
const [runs, setRuns] = createSignal<SavedRun[]>([]);
export { runs };

export const saveRun = (label: string, result: BacktestResult) =>
  setRuns([{ id: next++, label, result }, ...runs()].slice(0, KEEP));
export const dropRun = (id: number) => setRuns(runs().filter((r) => r.id !== id));
export const clearRuns = () => setRuns([]);
