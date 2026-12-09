// Feed scheduler: opened from the scheduler badge (top right). Every information feed
// (each news source, quotes and marks, the trading-crew cycle) with its own interval and an
// on/off switch; changes are saved by the backend (schedule.json).
import { For, Show, createSignal, onCleanup, onMount } from "solid-js";
import { call } from "../lib/backend";
import { scheduler, setScheduler } from "../lib/store";
import type { FeedSetting, SchedulerStatus } from "../lib/types";

const UNITS: [string, number][] = [["sec", 1], ["min", 60], ["hr", 3600]];
const bestUnit = (secs: number) => (secs % 3600 === 0 ? 3600 : secs % 60 === 0 ? 60 : 1);
const ago = (t: number | null) => {
  if (!t) return "never";
  const s = Math.max(0, Math.round(Date.now() / 1000 - t));
  return s < 90 ? `${s}s ago` : s < 5400 ? `${Math.round(s / 60)}m ago` : `${Math.round(s / 3600)}h ago`;
};
const span = (secs: number) => (secs % 3600 === 0 ? `${secs / 3600} hr` : secs % 60 === 0 ? `${secs / 60} min` : `${secs} sec`);

export function SchedulerPopup(props: { onClose: () => void }) {
  const [feeds, setFeeds] = createSignal<FeedSetting[]>([]);
  const [error, setError] = createSignal("");
  const load = () => call<FeedSetting[]>("schedule").then(setFeeds, (e) => setError(String(e)));
  const save = async (id: string, patch: { enabled?: boolean; interval_secs?: number }) => {
    try {
      setFeeds(await call<FeedSetting[]>("set_schedule", { id, ...patch }));
      setError("");
    } catch (e) {
      setError(String(e));
    }
  };
  const toggleMaster = async () => {
    try { setScheduler(await call<SchedulerStatus>("scheduler", { on: !scheduler()?.enabled })); } catch (e) { setError(String(e)); }
  };
  onMount(() => {
    void load();
    const t = window.setInterval(() => void load(), 5000);
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") props.onClose(); };
    const onDown = (e: MouseEvent) => {
      const el = e.target as Element;
      if (!el.closest(".sched-pop") && !el.closest("[data-testid=scheduler-status]")) props.onClose();
    };
    window.addEventListener("keydown", onKey);
    document.addEventListener("mousedown", onDown);
    onCleanup(() => { window.clearInterval(t); window.removeEventListener("keydown", onKey); document.removeEventListener("mousedown", onDown); });
  });
  const groups = () => [
    ["News sources", feeds().filter((f) => f.kind === "news")],
    ["Market data and agents", feeds().filter((f) => f.kind !== "news")],
  ] as const;
  return (
    <div class="sched-pop" role="dialog" aria-label="Feed scheduler" data-testid="scheduler-popup">
      <div class="sched-pop-h">
        <b>Feed scheduler</b>
        <span class="dim">how often each feed comes in</span>
        <div class="grow" />
        <button class="btn" classList={{ on: !!scheduler()?.enabled }} onClick={() => void toggleMaster()} data-testid="scheduler-toggle" data-tip="Master switch for quote marks and trading-crew cycles. News keeps its own switches below.">
          Scheduler {scheduler()?.enabled ? "on" : "off"}
        </button>
      </div>
      <Show when={error()}><div class="err">{error()}</div></Show>
      <For each={groups()}>
        {([title, list]) => (
          <>
            <h4>{title}</h4>
            <For each={list}>{(f) => <FeedRow f={f} save={save} />}</For>
          </>
        )}
      </For>
      <div class="dim sched-foot">Intervals are clamped to each feed's allowed range. The trading crew only runs during US market hours.</div>
    </div>
  );
}

function FeedRow(props: { f: FeedSetting; save: (id: string, p: { enabled?: boolean; interval_secs?: number }) => Promise<void> }) {
  const f = () => props.f;
  const [unit, setUnit] = createSignal(bestUnit(props.f.interval_secs));
  const commit = (v: number) => {
    if (!Number.isFinite(v) || v <= 0) return;
    void props.save(f().id, { interval_secs: Math.round(v * unit()) });
  };
  return (
    <div class="sched-row" classList={{ off: !f().enabled }} data-testid={`feed-${f().id}`}>
      <label class="sched-name" data-tip={f().detail}>
        <input type="checkbox" checked={f().enabled} onChange={(e) => void props.save(f().id, { enabled: e.currentTarget.checked })} data-testid={`feed-on-${f().id}`} />
        <span>
          <b>{f().name}</b>
          <span class="dim">{f().detail}</span>
        </span>
      </label>
      <div class="sched-every" data-tip={`Allowed: ${span(f().min_secs)} to ${span(f().max_secs)}`}>
        <span class="dim">every</span>
        <input
          type="number"
          min="1"
          value={f().interval_secs / unit()}
          onChange={(e) => commit(Number(e.currentTarget.value))}
          data-testid={`feed-every-${f().id}`}
        />
        <select value={String(unit())} onChange={(e) => setUnit(Number(e.currentTarget.value))}>
          <For each={UNITS}>{([l, v]) => <option value={String(v)}>{l}</option>}</For>
        </select>
      </div>
      <div class="sched-last dim" data-tip={f().last_error ?? "Last time this feed was fetched"}>
        <span classList={{ down: !!f().last_error }}>{f().last_error ? "failed " : ""}{ago(f().last_run)}</span>
        <Show when={f().kind === "news"}><span>{f().items} items</span></Show>
      </div>
    </div>
  );
}
