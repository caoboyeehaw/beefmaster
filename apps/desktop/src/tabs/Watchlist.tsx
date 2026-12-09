// Watchlist: a market heatmap of large US companies (tile area = market cap, color = today's
// move), sector moves and breadth, and the user's own list of symbols.
import { For, Show, createMemo, createSignal, onCleanup, onMount } from "solid-js";
import { call } from "../lib/backend";
import { compact, num } from "../lib/fmt";
import { createPoll } from "../lib/poll";
import { setSymbol, setTab } from "../lib/store";
import { squarify } from "../lib/treemap";
import type { MapTile } from "../lib/bindings/MapTile";
import type { Quote } from "../lib/types";

const KEY = "beefmaster.watchlist";
const DEFAULT_LIST = ["SPY", "QQQ", "DIA", "IWM", "^VIX", "TLT", "GLD", "BTC-USD", "AAPL", "NVDA", "TSLA"];
const HEADER = 14; // sector label strip, px
/** Percent move at which a tile reaches full color. */
const FULL = 3;

const loadList = (): string[] => {
  try { const v = JSON.parse(localStorage.getItem(KEY) ?? "null"); return Array.isArray(v) && v.every((s) => typeof s === "string") ? v : DEFAULT_LIST; } catch { return DEFAULT_LIST; }
};
/** Dollar size: $5.12T, $412B, $9.8M. */
const bigUsd = (n: number) => (n >= 1e12 ? `$${(n / 1e12).toFixed(2)}T` : n >= 1e9 ? `$${(n / 1e9).toFixed(0)}B` : `$${compact(n)}`);
const pct = (v: number) => `${v >= 0 ? "+" : ""}${v.toFixed(2)}%`;
/** Tile color: flat grey through to full green or red at ±FULL%. CSS variables, so themes work. */
export const heat = (chg: number) => {
  const t = Math.min(100, Math.round((Math.abs(chg) / FULL) * 100));
  return `color-mix(in srgb, var(${chg >= 0 ? "--heat-up" : "--heat-down"}) ${t}%, var(--heat-flat))`;
};
const chart = (sym: string) => { setSymbol(sym); setTab("Charts"); };

export function Watchlist() {
  const map = createPoll(() => call<MapTile[]>("market_map"), 30_000);
  const [list, setList] = createSignal(loadList());
  const quotes = createPoll(() => call<Quote[]>("quotes", { symbols: list() }), 10_000);
  const [input, setInput] = createSignal("");
  const save = (l: string[]) => { setList(l); localStorage.setItem(KEY, JSON.stringify(l)); void quotes.reload(); };
  const add = () => {
    const s = input().trim().toUpperCase();
    if (s && !list().includes(s)) save([...list(), s]);
    setInput("");
  };

  const sectors = createMemo(() => {
    const m = new Map<string, MapTile[]>();
    for (const t of map.data() ?? []) m.set(t.sector, [...(m.get(t.sector) ?? []), t]);
    return [...m.entries()].map(([name, tiles]) => {
      const cap = tiles.reduce((a, t) => a + t.market_cap, 0);
      return { name, tiles, cap, chg: tiles.reduce((a, t) => a + t.change_pct * t.market_cap, 0) / cap };
    }).sort((a, b) => b.cap - a.cap);
  });
  const breadth = createMemo(() => {
    const t = map.data() ?? [];
    const cap = t.reduce((a, x) => a + x.market_cap, 0);
    return { up: t.filter((x) => x.change_pct > 0).length, down: t.filter((x) => x.change_pct < 0).length, n: t.length, chg: cap ? t.reduce((a, x) => a + x.change_pct * x.market_cap, 0) / cap : 0, cap };
  });

  // Heatmap size follows its box.
  let box!: HTMLDivElement;
  const [size, setSize] = createSignal({ w: 900, h: 560 });
  onMount(() => {
    const ro = new ResizeObserver(() => setSize({ w: box.clientWidth, h: box.clientHeight }));
    ro.observe(box);
    onCleanup(() => ro.disconnect());
  });
  const layout = createMemo(() => {
    const { w, h } = size();
    return squarify(sectors().map((s) => ({ value: s.cap, item: s })), { x: 0, y: 0, w, h }).map((sr) => ({
      ...sr,
      tiles: squarify(sr.item.tiles.map((t) => ({ value: t.market_cap, item: t })), { x: sr.x + 1, y: sr.y + HEADER, w: Math.max(0, sr.w - 2), h: Math.max(0, sr.h - HEADER - 1) }),
    }));
  });

  return (
    <div class="tab watchlist" data-testid="view-watchlist">
      <section class="pane heat-pane">
        <h3 class="pool-h">
          Market map <span class="dim">largest US companies · area = market cap · color = today's move (full at ±{FULL}%) · click a tile to chart it</span>
          <div class="grow" />
          <Show when={map.data()}>
            <span class="heat-stat" data-tip="Market-cap-weighted average move of every company on the map"><span class="dim">weighted</span> <b class={breadth().chg >= 0 ? "up" : "down"}>{pct(breadth().chg)}</b></span>
            <span class="heat-stat" data-tip="Companies up vs down today"><b class="up">{breadth().up}</b> <span class="dim">up</span> <b class="down">{breadth().down}</b> <span class="dim">down of {breadth().n}</span></span>
          </Show>
        </h3>
        <Show when={map.error()}><div class="err">{map.error()}</div></Show>
        <div class="heatmap" ref={box} data-testid="heatmap">
          <Show when={map.data()} fallback={<div class="empty">{map.error() ? "market map unavailable" : "loading the market map…"}</div>}>
            <For each={layout()}>
              {(s) => (
                <>
                  <div class="heat-sector" style={{ left: `${s.x}px`, top: `${s.y}px`, width: `${s.w}px`, height: `${s.h}px` }}>
                    <span class="heat-sector-h">{s.item.name} <span class={s.item.chg >= 0 ? "up" : "down"}>{pct(s.item.chg)}</span></span>
                  </div>
                  <For each={s.tiles}>
                    {(t) => {
                      const big = () => Math.min(t.w, t.h);
                      return (
                        <button
                          class="heat-tile"
                          style={{ left: `${t.x}px`, top: `${t.y}px`, width: `${t.w}px`, height: `${t.h}px`, background: heat(t.item.change_pct), "font-size": `${Math.max(9, Math.min(22, big() / 4.2))}px` }}
                          data-testid={`tile-${t.item.symbol}`}
                          data-tip={`${t.item.name} (${t.item.symbol}) · ${num(t.item.price)} · ${pct(t.item.change_pct)} · cap ${bigUsd(t.item.market_cap)}`}
                          onClick={() => chart(t.item.symbol)}
                        >
                          <Show when={big() > 22}>
                            <b>{t.item.symbol}</b>
                            <Show when={big() > 34}><span>{pct(t.item.change_pct)}</span></Show>
                          </Show>
                        </button>
                      );
                    }}
                  </For>
                </>
              )}
            </For>
          </Show>
        </div>
      </section>

      <aside class="watch-side">
        <section class="pane">
          <h3>Sectors <span class="dim">cap-weighted move</span></h3>
          <div class="sector-bars" data-testid="sector-bars">
            <For each={[...sectors()].sort((a, b) => b.chg - a.chg)}>
              {(s) => {
                const max = () => Math.max(0.5, ...sectors().map((x) => Math.abs(x.chg)));
                return (
                  <div class="sector-bar" data-tip={`${s.name}: ${s.tiles.length} companies, ${bigUsd(s.cap)} total cap`}>
                    <span>{s.name}</span>
                    <span class="sector-track">
                      <i classList={{ up: s.chg >= 0, down: s.chg < 0 }} style={{ width: `${(Math.abs(s.chg) / max()) * 50}%`, [s.chg >= 0 ? "left" : "right"]: "50%" }} />
                    </span>
                    <b class={s.chg >= 0 ? "up" : "down"}>{pct(s.chg)}</b>
                  </div>
                );
              }}
            </For>
          </div>
        </section>
        <section class="pane">
          <h3>Your watchlist</h3>
          <form class="watch-add" onSubmit={(e) => { e.preventDefault(); add(); }}>
            <input placeholder="Add symbol (e.g. AMD)" value={input()} onInput={(e) => setInput(e.currentTarget.value)} data-testid="watch-input" />
            <button class="btn" type="submit" data-testid="watch-add">Add</button>
          </form>
          <Show when={quotes.error()}><div class="err">{quotes.error()}</div></Show>
          <table class="grid watch-table" data-testid="watch-table">
            <thead><tr><th>Symbol</th><th class="r">Last</th><th class="r">Change</th><th class="r">Volume</th><th /></tr></thead>
            <tbody>
              <For each={list()}>
                {(sym) => {
                  const q = () => quotes.data()?.find((x) => x.symbol.toUpperCase() === sym.toUpperCase());
                  return (
                    <tr class="watch-row" onClick={() => chart(sym)} data-tip={q()?.name ?? sym}>
                      <td><span class="heat-chip" style={{ background: heat(q()?.change_pct ?? 0) }} />{sym}</td>
                      <td class="r">{q() ? num(q()!.price) : "—"}</td>
                      <td class={`r ${(q()?.change_pct ?? 0) >= 0 ? "up" : "down"}`}>{q() ? pct(q()!.change_pct) : "—"}</td>
                      <td class="r dim">{q() ? compact(q()!.volume) : "—"}</td>
                      <td class="r"><button class="icon-btn watch-del" data-tip={`Remove ${sym}`} onClick={(e) => { e.stopPropagation(); save(list().filter((s) => s !== sym)); }}><svg viewBox="0 0 14 14"><path d="M3 3l8 8M11 3l-8 8" /></svg></button></td>
                    </tr>
                  );
                }}
              </For>
            </tbody>
          </table>
        </section>
      </aside>
    </div>
  );
}
