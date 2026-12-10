// Small building blocks of the Backtest tab: a themed heat grid and a stat table.
import { For, Show } from "solid-js";

/** Cell background for a value `z` in -1..1: green above zero, red below, from the theme's heat colors. */
export const heatBg = (z: number | null) => {
  if (z == null || !Number.isFinite(z)) return undefined;
  const p = Math.round(Math.min(1, Math.abs(z)) * 78);
  return `color-mix(in srgb, var(${z >= 0 ? "--heat-up" : "--heat-down"}) ${p}%, var(--panel))`;
};

export interface HeatCell { v: number | null; z: number | null; text: string; tip: string; best?: boolean }

/** A labelled grid of coloured cells. `rows` are rendered top to bottom. */
export function Heat(props: { testid?: string; cols: string[]; rows: { label: string; cells: HeatCell[]; extra?: HeatCell }[]; extraLabel?: string; corner?: string }) {
  return (
    <table class="bt-heat" data-testid={props.testid}>
      <thead>
        <tr>
          <th>{props.corner ?? ""}</th>
          <For each={props.cols}>{(c) => <th>{c}</th>}</For>
          <Show when={props.extraLabel}><th class="sep">{props.extraLabel}</th></Show>
        </tr>
      </thead>
      <tbody>
        <For each={props.rows}>
          {(r) => (
            <tr>
              <th>{r.label}</th>
              <For each={r.cells}>
                {(c) => <td classList={{ best: c.best }} style={{ background: heatBg(c.z) }} data-tip={c.tip}>{c.text}</td>}
              </For>
              <Show when={r.extra}>{(e) => <td class="sep" style={{ background: heatBg(e().z) }} data-tip={e().tip}>{e().text}</td>}</Show>
            </tr>
          )}
        </For>
      </tbody>
    </table>
  );
}

export interface StatRow { label: string; value: string; tip: string; cls?: string }

/** Label / value rows, every one with a hover explanation. */
export function StatTable(props: { title: string; rows: StatRow[]; testid?: string }) {
  return (
    <div class="bt-stats" data-testid={props.testid}>
      <h3>{props.title}</h3>
      <table class="grid">
        <tbody>
          <For each={props.rows}>
            {(r) => <tr data-tip={r.tip}><td>{r.label}</td><td class={`r ${r.cls ?? ""}`}>{r.value}</td></tr>}
          </For>
        </tbody>
      </table>
    </div>
  );
}
