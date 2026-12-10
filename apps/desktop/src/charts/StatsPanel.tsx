// Statistics side panel: numbers for the symbol and the visible range, each with a hover note.
import { For, Show, type JSX } from "solid-js";
import type { ChartStats } from "../lib/bindings/ChartStats";
import { num } from "../lib/fmt";
import { fmtVal } from "./model";

const pct = (v: number | null | undefined, signed = true) => (v == null || !Number.isFinite(v) ? "—" : `${signed && v > 0 ? "+" : ""}${v.toFixed(2)}%`);
const cls = (v: number | null | undefined) => (v == null ? "" : v > 0 ? "up" : v < 0 ? "down" : "");

function Row(props: { label: string; value: JSX.Element | string; tip: string; tone?: number | null; id?: string }) {
  return (
    <div class="st-row" data-tip={props.tip} data-testid={props.id ? `stat-${props.id}` : undefined}>
      <span>{props.label}</span>
      <b class={cls(props.tone)}>{props.value}</b>
    </div>
  );
}

export function StatsPanel(props: { symbol: string; stats: ChartStats | null; loading: boolean; error: string }) {
  const s = () => props.stats;
  return (
    <div class="stats" data-testid="stats-panel">
      <h3>Statistics · {props.symbol}</h3>
      <Show when={props.error}><div class="err">{props.error}</div></Show>
      <Show when={s()} fallback={<div class="empty">{props.loading ? "loading…" : "no data"}</div>}>
        {(st) => (
          <>
            <Row id="last" label="Last" value={num(st().last)} tone={st().change} tip="Most recent daily close (delayed quote data)" />
            <Row id="change" label="Day change" value={`${num(st().change)} (${pct(st().change_pct)})`} tone={st().change} tip="Last close versus the previous trading day's close" />

            <h3>Visible range · {st().range_bars} bars</h3>
            <Row id="range-high" label="High" value={num(st().range_high)} tip="Highest price among the bars on screen" />
            <Row id="range-low" label="Low" value={num(st().range_low)} tip="Lowest price among the bars on screen" />
            <Row id="range-return" label="Return" value={pct(st().range_return_pct)} tone={st().range_return_pct} tip="Price change from the first to the last bar on screen" />
            <Row id="dd-high" label="Off range high" value={pct(st().dd_from_range_high_pct)} tone={st().dd_from_range_high_pct} tip="How far the last close sits below the highest close in the visible range (drawdown from the high)" />
            <Row id="max-dd" label="Max drawdown" value={pct(st().max_dd_range_pct)} tone={st().max_dd_range_pct} tip="Worst peak-to-trough fall of the closing price inside the visible range" />
            <Row id="sharpe" label="Sharpe" value={num(st().sharpe_range)} tip="Mean return over its volatility, annualized, zero risk-free rate, from the visible bars. Above 1 is good; very short ranges are noisy" />
            <Row id="sortino" label="Sortino" value={num(st().sortino_range)} tip="Like Sharpe but only down moves count as risk: mean return over downside deviation, annualized" />

            <h3>52 weeks</h3>
            <Row id="high52" label="High" value={num(st().high_52w)} tip="Highest intraday price in the last 52 weeks" />
            <Row id="low52" label="Low" value={num(st().low_52w)} tip="Lowest intraday price in the last 52 weeks" />
            <Row id="from-high" label="From high" value={pct(st().dist_52w_high_pct)} tone={st().dist_52w_high_pct} tip="Percent the last close is below the 52-week high (0% means at the high)" />
            <Row id="from-low" label="From low" value={pct(st().dist_52w_low_pct)} tone={st().dist_52w_low_pct} tip="Percent the last close is above the 52-week low" />

            <h3>Volume and volatility</h3>
            <Row id="avg-vol" label="Avg volume 20d" value={fmtVal(st().avg_volume_20)} tip="Average daily shares traded over the 20 sessions before the last one" />
            <Row id="rel-vol" label="Relative volume" value={st().rel_volume == null ? "—" : `${st().rel_volume!.toFixed(2)}x`} tip="Last session's volume divided by the 20-day average: above 1.5x is unusual activity" />
            <Row id="atr" label="ATR 14" value={`${num(st().atr_14)} (${pct(st().atr_pct, false)})`} tip="Average true range: the typical daily range in dollars and as a percent of price. Useful for stop distances and sizing" />
            <Row id="vol20" label="Volatility 20d" value={pct(st().vol_20, false)} tip="Annualized standard deviation of daily log returns over 20 sessions (realized volatility)" />
            <Row id="vol60" label="Volatility 60d" value={pct(st().vol_60, false)} tip="Same over 60 sessions: compare with the 20-day figure to see if volatility is rising or fading" />

            <h3>Versus SPY</h3>
            <Row id="beta" label="Beta" value={num(st().beta)} tip="How much the stock moves per 1% move in SPY, from one year of daily returns. 1.5 means 50% more swing than the market" />
            <Row id="corr" label="Correlation" value={num(st().correlation)} tip="How closely daily returns track SPY, from -1 to +1. Low values mean it moves on its own news" />

            <h3>Returns</h3>
            <Row id="r1w" label="1 week" value={pct(st().ret_1w)} tone={st().ret_1w} tip="Change over the last 5 trading days (dividend-adjusted)" />
            <Row id="r1m" label="1 month" value={pct(st().ret_1m)} tone={st().ret_1m} tip="Change over the last 21 trading days" />
            <Row id="r3m" label="3 months" value={pct(st().ret_3m)} tone={st().ret_3m} tip="Change over the last 63 trading days" />
            <Row id="rytd" label="Year to date" value={pct(st().ret_ytd)} tone={st().ret_ytd} tip="Change since the last close of the previous calendar year" />
            <Row id="r1y" label="1 year" value={pct(st().ret_1y)} tone={st().ret_1y} tip="Change over the last 252 trading days" />

            <h3>Support and resistance</h3>
            <Show when={st().levels.length} fallback={<div class="empty">no clear levels</div>}>
              <For each={st().levels}>
                {(l) => (
                  <div class="st-row" data-tip={l.kind === "resistance" ? `Resistance: price turned down ${l.touches} times near here in the last 6 months, so sellers may appear again` : `Support: price turned up ${l.touches} times near here in the last 6 months, so buyers may appear again`} data-testid={`level-${l.kind}`}>
                    <span>{l.kind === "resistance" ? "Resistance" : "Support"} <span class="dim">×{l.touches}</span></span>
                    <b class={l.kind === "resistance" ? "down" : "up"}>{num(l.price)}</b>
                  </div>
                )}
              </For>
            </Show>
          </>
        )}
      </Show>
    </div>
  );
}
