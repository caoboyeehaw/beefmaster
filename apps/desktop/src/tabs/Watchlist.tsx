// Watchlist: a market heatmap of large US companies grouped by sector and industry (tile area =
// market cap, color = today's move; click a sector or industry header to zoom), sector and
// industry moves and breadth, and the user's own list of symbols.
import { For, Show, createMemo, createSignal, onCleanup, onMount } from "solid-js";
import { call } from "../lib/backend";
import { compact, num } from "../lib/fmt";
import { createPoll } from "../lib/poll";
import { setSymbol, setTab } from "../lib/store";
import { squarify } from "../lib/treemap";
import type { MapTile } from "../lib/bindings/MapTile";
import type { Quote } from "../lib/types";
import { MicButton } from "../components/MicButton";

const KEY = "beefmaster.watchlist";
const DEFAULT_LIST = ["SPY", "QQQ", "DIA", "IWM", "^VIX", "TLT", "GLD", "BTC-USD", "AAPL", "NVDA", "TSLA"];
const HEADER = 14; // sector label strip, px
const IND_H = 13; // industry label strip, px (only when the industry box has room)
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

/** A set of companies with its total cap and cap-weighted move. */
interface Group { name: string; tiles: MapTile[]; cap: number; chg: number }
type Industry = Group & { sector: string };
type Sector = Group & { industries: Industry[] };
/** What the heatmap shows: everything, one sector, or one industry of a sector. */
type Zoom = { sector: string; industry?: string } | null;

const group = (name: string, tiles: MapTile[]): Group => {
  const cap = tiles.reduce((a, t) => a + t.market_cap, 0);
  return { name, tiles, cap, chg: cap ? tiles.reduce((a, t) => a + t.change_pct * t.market_cap, 0) / cap : 0 };
};
/** Groups tiles by `key`, keeping first-seen order. */
const groupBy = (tiles: MapTile[], key: (t: MapTile) => string) => {
  const m = new Map<string, MapTile[]>();
  for (const t of tiles) m.set(key(t), [...(m.get(key(t)) ?? []), t]);
  return [...m.entries()];
};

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

  const sectors = createMemo((): Sector[] =>
    groupBy(map.data() ?? [], (t) => t.sector).map(([name, tiles]) => ({
      ...group(name, tiles),
      industries: groupBy(tiles, (t) => t.industry).map(([ind, ts]) => ({ ...group(ind, ts), sector: name })).sort((a, b) => b.cap - a.cap),
    })).sort((a, b) => b.cap - a.cap));
  const industries = createMemo(() => sectors().flatMap((s) => s.industries));

  // Zoom: the heatmap shows all sectors, one sector, or one industry. Esc steps back out.
  const [zoom, setZoom] = createSignal<Zoom>(null);
  const out = () => { const z = zoom(); setZoom(z?.industry ? { sector: z.sector } : null); };
  const shown = createMemo((): Sector[] => {
    const z = zoom();
    const s = z && sectors().find((x) => x.name === z.sector);
    if (!s) return sectors();
    const ind = z.industry ? s.industries.filter((i) => i.name === z.industry) : [];
    return [ind.length ? { ...s, industries: ind } : s];
  });
  const breadth = createMemo(() => {
    const t = shown().flatMap((s) => s.industries.flatMap((i) => i.tiles));
    return { ...group("", t), up: t.filter((x) => x.change_pct > 0).length, down: t.filter((x) => x.change_pct < 0).length, n: t.length };
  });

  // Heatmap size follows its box.
  let box!: HTMLDivElement;
  const [size, setSize] = createSignal({ w: 900, h: 560 });
  onMount(() => {
    const ro = new ResizeObserver(() => setSize({ w: box.clientWidth, h: box.clientHeight }));
    ro.observe(box);
    const key = (e: KeyboardEvent) => { if (e.key === "Escape" && zoom() && !(e.target instanceof HTMLInputElement)) out(); };
    window.addEventListener("keydown", key);
    onCleanup(() => { ro.disconnect(); window.removeEventListener("keydown", key); });
  });
  // Sectors, then industries inside each (with a label strip when there is room), then companies.
  const layout = createMemo(() => {
    const { w, h } = size();
    return squarify(shown().map((s) => ({ value: s.cap, item: s })), { x: 0, y: 0, w, h }).map((sr) => ({
      ...sr,
      industries: squarify(sr.item.industries.map((i) => ({ value: i.cap, item: i })), { x: sr.x + 1, y: sr.y + HEADER, w: Math.max(0, sr.w - 2), h: Math.max(0, sr.h - HEADER - 1) }).map((ir) => {
        const label = ir.w >= 64 && ir.h >= 44;
        const top = label ? IND_H : 1;
        return { ...ir, label, tiles: squarify(ir.item.tiles.map((t) => ({ value: t.market_cap, item: t })), { x: ir.x + 1, y: ir.y + top, w: Math.max(0, ir.w - 2), h: Math.max(0, ir.h - top - 1) }) };
      }),
    }));
  });
  const zoomTo = (sector: string, industry?: string) => {
    const z = zoom();
    // Clicking the header of what is already zoomed steps back out.
    setZoom(z?.sector === sector && z.industry === industry ? (industry ? { sector } : null) : { sector, industry });
  };

  // Side panel: sectors (each opens to its industries) or every industry ranked flat.
  const [view, setView] = createSignal<"sectors" | "industries">("sectors");
  const [open, setOpen] = createSignal<ReadonlySet<string>>(new Set());
  const toggle = (name: string) => { const o = new Set(open()); if (!o.delete(name)) o.add(name); setOpen(o); };
  const rows = createMemo(() => view() === "industries" ? [...industries()].sort((a, b) => b.chg - a.chg) : [...sectors()].sort((a, b) => b.chg - a.chg));
  /** One bar scale for every row on screen, so bars compare. */
  const scale = createMemo(() => Math.max(0.5, ...rows().map((g) => Math.abs(g.chg)), ...sectors().filter((s) => view() === "sectors" && open().has(s.name)).flatMap((s) => s.industries.map((i) => Math.abs(i.chg)))));
  const Bar = (p: { g: Group }) => (
    <>
      <span class="sector-track">
        <i classList={{ up: p.g.chg >= 0, down: p.g.chg < 0 }} style={{ width: `${(Math.abs(p.g.chg) / scale()) * 50}%`, [p.g.chg >= 0 ? "left" : "right"]: "50%" }} />
      </span>
      <b class={p.g.chg >= 0 ? "up" : "down"}>{pct(p.g.chg)}</b>
    </>
  );
  const IndustryRow = (p: { i: Industry; nested?: boolean }) => (
    <button
      class="sector-bar ind"
      classList={{ nested: p.nested, on: zoom()?.industry === p.i.name }}
      data-testid={`industry-row-${p.i.name}`}
      data-tip={`${p.i.sector} › ${p.i.name}\n${p.i.tiles.length} companies, ${bigUsd(p.i.cap)} total cap\n${p.i.tiles.map((t) => t.symbol).join(" ")}\nClick to zoom the map`}
      onClick={() => setZoom({ sector: p.i.sector, industry: p.i.name })}
    >
      <span class="sector-name">{p.i.name} <span class="dim">{p.i.tiles.length}</span></span>
      <Bar g={p.i} />
    </button>
  );

  return (
    <div class="tab watchlist" data-testid="view-watchlist">
      <section class="pane heat-pane">
        <h3 class="pool-h">
          Market map
          <Show when={zoom()} fallback={<span class="dim">largest US companies by sector and industry · area = market cap · color = today's move (full at ±{FULL}%) · click a header to zoom, a tile to chart</span>}>
            {(z) => (
              <span class="heat-crumbs" data-testid="heat-crumbs">
                <button data-testid="heat-all" data-tip="Back to every sector (Esc steps out)" onClick={() => setZoom(null)}>All sectors</button>
                <span class="dim">›</span>
                <Show when={z().industry} fallback={<b>{z().sector}</b>}>
                  <button data-tip={`Back to all of ${z().sector}`} onClick={() => setZoom({ sector: z().sector })}>{z().sector}</button>
                  <span class="dim">›</span>
                  <b>{z().industry}</b>
                </Show>
              </span>
            )}
          </Show>
          <div class="grow" />
          <Show when={map.data()}>
            <span class="heat-stat" data-tip="Market-cap-weighted average move of every company on the map"><span class="dim">weighted</span> <b class={breadth().chg >= 0 ? "up" : "down"}>{pct(breadth().chg)}</b></span>
            <span class="heat-stat" data-tip="Companies up vs down today"><b class="up">{breadth().up}</b> <span class="dim">up</span> <b class="down">{breadth().down}</b> <span class="dim">down of {breadth().n}</span></span>
          </Show>
        </h3>
        <Show when={map.error()}><div class="err">{map.error()}</div></Show>
        <div class="heatmap" classList={{ zoomed: !!zoom() }} ref={box} data-testid="heatmap">
          <Show when={map.data()} fallback={<div class="empty">{map.error() ? "market map unavailable" : "loading the market map…"}</div>}>
            <For each={layout()}>
              {(s) => (
                <>
                  <div class="heat-sector" style={{ left: `${s.x}px`, top: `${s.y}px`, width: `${s.w}px`, height: `${s.h}px` }}>
                    <button
                      class="heat-sector-h"
                      data-testid={`heat-sector-${s.item.name}`}
                      data-tip={`${s.item.name}: ${s.item.tiles.length} companies in ${s.item.industries.length === 1 ? s.item.industries[0].name : `${s.item.industries.length} industries`}, ${bigUsd(s.item.cap)} total cap\n${zoom() ? "Click to step back out" : "Click to zoom in"}`}
                      onClick={() => zoomTo(s.item.name)}
                    >
                      {s.item.name} <span class={s.item.chg >= 0 ? "up" : "down"}>{pct(s.item.chg)}</span>
                    </button>
                  </div>
                  <For each={s.industries}>
                    {(ir) => (
                      <>
                        <Show when={ir.label}>
                          <button
                            class="heat-industry-h"
                            style={{ left: `${ir.x + 1}px`, top: `${ir.y}px`, width: `${Math.max(0, ir.w - 2)}px` }}
                            data-testid={`heat-industry-${ir.item.name}`}
                            data-tip={`${ir.item.sector} › ${ir.item.name}: ${ir.item.tiles.length} companies, ${bigUsd(ir.item.cap)} total cap\n${zoom()?.industry ? "Click to step back out" : "Click to zoom in"}`}
                            onClick={() => zoomTo(ir.item.sector, ir.item.name)}
                          >
                            {ir.item.name} <Show when={ir.w >= 130}><span class={ir.item.chg >= 0 ? "up" : "down"}>{pct(ir.item.chg)}</span></Show>
                          </button>
                        </Show>
                        <For each={ir.tiles}>
                          {(t) => {
                            const big = () => Math.min(t.w, t.h);
                            return (
                              <button
                                class="heat-tile"
                                style={{ left: `${t.x}px`, top: `${t.y}px`, width: `${t.w}px`, height: `${t.h}px`, background: heat(t.item.change_pct), "font-size": `${Math.max(9, Math.min(26, big() / 4.2))}px` }}
                                data-testid={`tile-${t.item.symbol}`}
                                data-tip={`${t.item.sector} › ${t.item.industry}\n${t.item.name} (${t.item.symbol})\n${num(t.item.price)} · ${pct(t.item.change_pct)} · cap ${bigUsd(t.item.market_cap)}`}
                                onClick={() => chart(t.item.symbol)}
                              >
                                <Show when={big() > 22}>
                                  <b>{t.item.symbol}</b>
                                  <Show when={big() > 34}><span>{pct(t.item.change_pct)}</span></Show>
                                  <Show when={big() > 110}><small>{t.item.name}</small></Show>
                                </Show>
                              </button>
                            );
                          }}
                        </For>
                      </>
                    )}
                  </For>
                </>
              )}
            </For>
          </Show>
        </div>
      </section>

      <aside class="watch-side">
        <section class="pane">
          <h3 class="pool-h">
            {view() === "sectors" ? "Sectors" : "Industries"} <span class="dim">cap-weighted move</span>
            <div class="grow" />
            <div class="seg" data-testid="sector-view">
              <button classList={{ on: view() === "sectors" }} data-testid="sector-view-sectors" data-tip="Sectors; click one to see its industries" onClick={() => setView("sectors")}>Sectors</button>
              <button classList={{ on: view() === "industries" }} data-testid="sector-view-industries" data-tip="Every industry, ranked by today's move" onClick={() => setView("industries")}>Industries</button>
            </div>
          </h3>
          <div class="sector-bars" data-testid="sector-bars">
            <Show when={view() === "sectors"} fallback={<For each={rows() as Industry[]}>{(i) => <IndustryRow i={i} />}</For>}>
              <For each={rows() as Sector[]}>
                {(s) => (
                  <>
                    <button
                      class="sector-bar"
                      classList={{ open: open().has(s.name), on: zoom()?.sector === s.name && !zoom()?.industry }}
                      data-testid={`sector-row-${s.name}`}
                      data-tip={`${s.name}: ${s.tiles.length} companies in ${s.industries.length} industries, ${bigUsd(s.cap)} total cap\nClick to ${open().has(s.name) ? "hide" : "show"} its industries`}
                      onClick={() => toggle(s.name)}
                    >
                      <span class="sector-name"><svg class="chev" viewBox="0 0 10 10"><path d="M3 2l4 3-4 3" /></svg>{s.name}</span>
                      <Bar g={s} />
                    </button>
                    <Show when={open().has(s.name)}>
                      <For each={[...s.industries].sort((a, b) => b.chg - a.chg)}>{(i) => <IndustryRow i={i} nested />}</For>
                    </Show>
                  </>
                )}
              </For>
            </Show>
          </div>
        </section>
        <section class="pane">
          <h3>Your watchlist</h3>
          <form class="watch-add" onSubmit={(e) => { e.preventDefault(); add(); }}>
            <input placeholder="Add symbol (e.g. AMD)" value={input()} onInput={(e) => setInput(e.currentTarget.value)} data-testid="watch-input" />
            <MicButton symbol testid="watch-mic" />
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
