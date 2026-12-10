// The strategy catalog. Left: every strategy, searchable and filterable. Right: the selected
// strategy's about page: what it is, what the lab concluded, the sources it was built from,
// and its research entry.
import { For, Show, createMemo, createSignal, onMount } from "solid-js";
import { call } from "../lib/backend";
import { dateStr } from "../lib/fmt";
import { catalog, catalogError, loadCatalog, setBacktestSeed, setTab, viewCode } from "../lib/store";
import type { StrategyAbout, StrategyInfo } from "../lib/types";
import { Rating, openLabDoc } from "./Lab";
import { SkillDoc } from "./Profiles";
import { MicButton } from "../components/MicButton";

// Module-level so the open page and filters survive switching tabs.
const [selected, setSelected] = createSignal("");
const [query, setQuery] = createSignal("");
const [category, setCategory] = createSignal<"" | "equity" | "options">("");
const [evidence, setEvidence] = createSignal("");
const [verdict, setVerdict] = createSignal<"" | "beats" | "sheets">("");
const [about, setAbout] = createSignal<Record<string, StrategyAbout>>({});
const [aboutError, setAboutError] = createSignal("");

async function loadAbout() {
  if (Object.keys(about()).length) return;
  try {
    const list = await call<StrategyAbout[]>("strategy_about");
    setAbout(Object.fromEntries(list.map((a) => [a.id, a])));
    setAboutError("");
  } catch (e) {
    setAboutError(String(e));
  }
}

/** Beats buy-and-hold on Sharpe in at least half the symbols tested. */
const beatsHalf = (a?: StrategyAbout) => !!a?.lab && a.lab.symbols > 0 && a.lab.beats_bh * 2 >= a.lab.symbols;

type SortKey = "rating" | "name" | "oos_sharpe" | "edge" | "oos_cagr" | "oos_maxdd" | "beats" | "trades" | "sheets";
const [sortKey, setSortKey] = createSignal<SortKey>("rating");
const [sortDesc, setSortDesc] = createSignal(true);
const sortValue = (s: StrategyInfo, a: StrategyAbout | undefined, k: SortKey): number | string => {
  const l = a?.lab;
  const n = (v: number | undefined) => (v == null || !Number.isFinite(v) ? -Infinity : v);
  switch (k) {
    case "name": return s.name.toLowerCase();
    case "rating": return a?.rating ?? -1;
    case "oos_sharpe": return n(l?.oos_sharpe);
    case "edge": return l ? n(l.oos_sharpe - l.bh_sharpe) : -Infinity;
    case "oos_cagr": return n(l?.oos_cagr);
    case "oos_maxdd": return l ? -n(l.oos_maxdd) : -Infinity;
    case "beats": return l && l.symbols ? l.beats_bh / l.symbols : -1;
    case "trades": return n(l?.trades_per_year);
    case "sheets": return a?.sheets.length ?? 0;
  }
};
const f2 = (v: number | undefined) => (v == null || !Number.isFinite(v) ? "—" : v.toFixed(2));
const p1 = (v: number | undefined) => (v == null || !Number.isFinite(v) ? "—" : `${(v * 100).toFixed(1)}%`);
const p0 = (v: number | undefined) => (v == null || !Number.isFinite(v) ? "—" : `${(v * 100).toFixed(0)}%`);
const COLS: { k: SortKey; label: string; tip: string }[] = [
  { k: "rating", label: "Rating", tip: "Viability out of 100 from the walk-forward lab, relative to the best strategy (= 100). Adjusts when the lab is re-run." },
  { k: "name", label: "Strategy", tip: "Name and catalog id" },
  { k: "oos_sharpe", label: "Sharpe", tip: "Median out-of-sample Sharpe across every symbol tested (vs buy-and-hold below)" },
  { k: "edge", label: "Δ B&H", tip: "Out-of-sample Sharpe minus buy-and-hold's Sharpe on the same symbols" },
  { k: "oos_cagr", label: "CAGR", tip: "Median out-of-sample yearly gain (vs buy-and-hold below)" },
  { k: "oos_maxdd", label: "Max DD", tip: "Median worst peak-to-trough loss out of sample (vs buy-and-hold below)" },
  { k: "beats", label: "Beats", tip: "Symbols where it beat buy-and-hold on Sharpe" },
  { k: "trades", label: "Trades/yr", tip: "Median trades per year out of sample" },
  { k: "sheets", label: "Sheets", tip: "Research crew performance sheets on this strategy" },
];

function matches(s: StrategyInfo, a: StrategyAbout | undefined): boolean {
  const q = query().trim().toLowerCase();
  if (q) {
    const hay = [s.id, s.name, s.citation, s.description, a?.entry ?? "", ...(a?.sources ?? []).map((x) => x.label)]
      .join(" ")
      .toLowerCase();
    if (!q.split(/\s+/).every((w) => hay.includes(w))) return false;
  }
  if (category() && s.category !== category()) return false;
  if (evidence() && (a?.evidence || "none") !== evidence()) return false;
  if (verdict() === "beats" && !beatsHalf(a)) return false;
  if (verdict() === "sheets" && !a?.sheets.length) return false;
  return true;
}

export function Research() {
  onMount(() => {
    void loadCatalog();
    void loadAbout();
  });
  // Name or id matches first, then matches in the research text and sources.
  const list = createMemo(() => {
    const hits = catalog().filter((s) => matches(s, about()[s.id]));
    const q = query().trim().toLowerCase();
    const named = (s: StrategyInfo) => (q && `${s.name} ${s.id}`.toLowerCase().includes(q) ? 0 : 1);
    const k = sortKey(), dir = sortDesc() ? -1 : 1;
    return [...hits].sort((x, y) => {
      if (q && named(x) !== named(y)) return named(x) - named(y);
      const a = sortValue(x, about()[x.id], k), b = sortValue(y, about()[y.id], k);
      return (a < b ? -1 : a > b ? 1 : 0) * dir;
    });
  });
  const current = createMemo(() => {
    const id = selected();
    return list().find((s) => s.id === id) ?? list()[0];
  });
  return (
    <div class="tab research catalog" data-testid="view-research">
      <Show when={catalogError() || aboutError()}><div class="err">{catalogError() || aboutError()}</div></Show>
      <div class="cat">
        <aside class="cat-list" data-testid="catalog-list">
          <div class="mic-row">
          <input
            class="cat-search"
            type="search"
            placeholder="Search strategies, authors, sources"
            value={query()}
            onInput={(e) => setQuery(e.currentTarget.value)}
            data-testid="catalog-search"
          />
          <MicButton testid="catalog-mic" />
          </div>
          <div class="cat-filters">
            <select value={category()} onChange={(e) => setCategory(e.currentTarget.value as never)} data-testid="filter-category">
              <option value="">Type: all</option>
              <option value="equity">Equity</option>
              <option value="options">Options</option>
            </select>
            <select value={evidence()} onChange={(e) => setEvidence(e.currentTarget.value)} data-testid="filter-evidence">
              <option value="">Evidence</option>
              <option value="A">A: peer-reviewed</option>
              <option value="B">B: one paper</option>
              <option value="C">C: practitioner</option>
              <option value="none">Not graded</option>
            </select>
            <select value={verdict()} onChange={(e) => setVerdict(e.currentTarget.value as never)} data-testid="filter-verdict">
              <option value="">Result</option>
              <option value="beats">Beats B&amp;H in half+</option>
              <option value="sheets">Has crew sheets</option>
            </select>
          </div>
          <div class="dim cat-count">{list().length} of {catalog().length} strategies · click a column to sort</div>
          <div class="cat-table-wrap">
            <table class="cat-table">
              <thead>
                <tr>
                  <For each={COLS}>
                    {(c) => (
                      <th
                        classList={{ sorted: sortKey() === c.k, num: c.k !== "name" }}
                        data-tip={c.tip}
                        data-testid={`sort-${c.k}`}
                        onClick={() => { if (sortKey() === c.k) setSortDesc(!sortDesc()); else { setSortKey(c.k); setSortDesc(c.k !== "name"); } }}
                      >
                        {c.label}{sortKey() === c.k ? (sortDesc() ? " ▾" : " ▴") : ""}
                      </th>
                    )}
                  </For>
                </tr>
              </thead>
              <tbody>
                <For each={list()}>
                  {(s) => {
                    const a = () => about()[s.id];
                    const l = () => a()?.lab;
                    return (
                      <tr classList={{ on: current()?.id === s.id }} onClick={() => setSelected(s.id)} data-testid={`card-${s.id}`}>
                        <td class="num"><Show when={a()?.rating != null} fallback={<span class="dim">—</span>}><Rating value={a()!.rating} /></Show></td>
                        <td class="nm">
                          <b>{s.name}</b>
                          <span class="dim">
                            {s.id}
                            <span class="badge">{s.category}</span>
                            <Show when={a()?.evidence}><span class="badge" data-tip="Evidence grade: A peer-reviewed, B one paper, C practitioner rule">{a()!.evidence}</span></Show>
                            <Show when={a()?.synthetic}><span class="badge" data-tip="Option prices are modelled, not historical quotes">†</span></Show>
                          </span>
                        </td>
                        <td class="num"><span classList={{ up: !!l() && l()!.oos_sharpe > l()!.bh_sharpe, down: !!l() && l()!.oos_sharpe < 0 }}>{f2(l()?.oos_sharpe)}</span><span class="sub">{f2(l()?.bh_sharpe)}</span></td>
                        <td class="num"><span classList={{ up: !!l() && l()!.oos_sharpe > l()!.bh_sharpe, down: !!l() && l()!.oos_sharpe < l()!.bh_sharpe }}>{l() ? `${l()!.oos_sharpe - l()!.bh_sharpe >= 0 ? "+" : ""}${f2(l()!.oos_sharpe - l()!.bh_sharpe)}` : "—"}</span></td>
                        <td class="num"><span classList={{ down: !!l() && l()!.oos_cagr < 0 }}>{p1(l()?.oos_cagr)}</span><span class="sub">{p1(l()?.bh_cagr)}</span></td>
                        <td class="num">{p0(l()?.oos_maxdd)}<span class="sub">{p0(l()?.bh_maxdd)}</span></td>
                        <td class="num" classList={{ up: beatsHalf(a()) }}>{l() ? `${l()!.beats_bh}/${l()!.symbols}` : "—"}</td>
                        <td class="num">{l() ? l()!.trades_per_year.toFixed(0) : "—"}</td>
                        <td class="num">{a()?.sheets.length || ""}</td>
                      </tr>
                    );
                  }}
                </For>
              </tbody>
            </table>
          </div>
        </aside>
        <Show when={current()} fallback={<div class="pane dim">No strategy matches these filters.</div>}>
          {(s) => <AboutPage s={s()} a={about()[s().id]} />}
        </Show>
      </div>
    </div>
  );
}

/** The entry as SkillDoc lines: bold heading as a title, wrapped lines joined, link markup
 *  reduced to its label (the Sources list above opens the links). */
function entryText(md: string): string {
  const out: string[] = [];
  for (const line of md.split("\n")) {
    const wrapped = /^\s+\S/.test(line) && !/^\s*[-*] /.test(line);
    if (wrapped && out.length) out[out.length - 1] += " " + line.trim();
    else out.push(line);
  }
  return out
    .join("\n")
    .replace(/^\*\*(.*)\*\*/, "# $1")
    .replace(/\s*\(\[(link|summary|release|paper|methodology|data)\]\([^)]*\)\)/g, "")
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1");
}

function AboutPage(props: { s: StrategyInfo; a: StrategyAbout | undefined }) {
  const s = () => props.s;
  const a = () => props.a;
  const open = (url: string) => void call("open_url", { url }).catch((e) => setAboutError(String(e)));
  return (
    <article class="cat-page" data-testid={`about-${s().id}`}>
      <section class="pane cat-head">
        <h2>{s().name}</h2>
        <div class="row">
          <span class="badge">{s().category}</span>
          <Show when={a()?.evidence}><span class="badge">evidence {a()!.evidence}</span></Show>
          <Show when={s().synthetic_options}><span class="badge">synthetic option prices</span></Show>
          <span class="dim">{s().id}</span>
        </div>
        <p>{s().description}</p>
        <div class="dim">
          symbols: {s().required_symbols.join(", ")}
          {s().params.length ? ` · params: ${s().params.map((p) => `${p.label} ${p.default}`).join(", ")}` : ""}
        </div>
        <div class="row">
          <button class="btn" data-testid={`backtest-this-${s().id}`} onClick={() => { setBacktestSeed(s().id); setTab("Backtest"); }}>Backtest this</button>
          <button class="btn" data-testid={`code-${s().id}`} onClick={() => viewCode(s().id)}>View code</button>
        </div>
      </section>

      <section class="pane" data-testid="about-conclusions">
        <h3>Conclusions</h3>
        <Show when={a()?.lab}>
          {(l) => (
            <div class="prof-stats">
              <div class="stat" data-tip="Viability out of 100, relative to the best strategy in the lab"><span class="dim">Rating</span><b><Rating value={a()!.rating} /></b></div>
              <div class="stat"><span class="dim">Sharpe (OOS median)</span><b>{f2(l().oos_sharpe)} <span class="dim">vs {f2(l().bh_sharpe)}</span></b></div>
              <div class="stat"><span class="dim">CAGR</span><b>{p1(l().oos_cagr)} <span class="dim">vs {p1(l().bh_cagr)}</span></b></div>
              <div class="stat"><span class="dim">Max drawdown</span><b>{p0(l().oos_maxdd)} <span class="dim">vs {p0(l().bh_maxdd)}</span></b></div>
              <div class="stat"><span class="dim">Calmar</span><b>{f2(l().oos_calmar)}</b></div>
              <div class="stat"><span class="dim">Beats buy-and-hold</span><b>{l().beats_bh}/{l().symbols}</b></div>
              <div class="stat" data-tip="Share of walk-forward test years that made money"><span class="dim">Profitable folds</span><b>{p0(l().folds_profitable)}</b></div>
              <div class="stat"><span class="dim">Trades per year</span><b>{l().trades_per_year.toFixed(0)}</b></div>
              <div class="stat" data-tip="Sharpe of the untuned default settings"><span class="dim">Default-params Sharpe</span><b>{f2(l().default_sharpe)}</b></div>
            </div>
          )}
        </Show>
        <Show when={a()?.conclusions.length} fallback={<div class="dim">The lab has not tested this strategy yet.</div>}>
          <ul class="cat-points">
            <For each={a()!.conclusions}>{(c) => <li>{c}</li>}</For>
          </ul>
        </Show>
        <Show when={a()?.studies.length}>
          <div class="dim">Studies: <For each={a()!.studies}>{(st, i) => <>{i() ? "; " : ""}{st.title} ({st.path})</>}</For></div>
        </Show>
      </section>

      <section class="pane" data-testid="about-sources">
        <h3>Sources</h3>
        <ul class="cat-sources">
          <li><span class="dim">Catalog citation:</span> {s().citation}</li>
          <For each={a()?.sources ?? []}>
            {(src) => (
              <li>
                <Show when={src.url} fallback={<span data-testid="about-citation">{src.label}</span>}>
                  <button class="linkish" title={src.url} onClick={() => open(src.url)} data-testid="about-source">{src.label}</button>
                  <span class="dim url">{new URL(src.url).hostname}</span>
                </Show>
              </li>
            )}
          </For>
        </ul>
        <Show when={!a()?.sources.some((x) => x.url)}>
          <div class="dim">No web link recorded for this entry; the citations above are the sources.</div>
        </Show>
      </section>

      <Show when={a()?.sheets.length}>
        <section class="pane" data-testid="about-sheets">
          <h3>Research crew sheets</h3>
          <For each={a()!.sheets}>
            {(d) => (
              <button class="cat-sheet" onClick={() => openLabDoc(d.id)} data-testid={`about-sheet-${d.id}`}>
                <Rating value={d.rating} />
                <span>{d.title}</span>
                <span class="dim">{d.author_name} · {dateStr(d.created_at)}</span>
              </button>
            )}
          </For>
        </section>
      </Show>

      <Show when={a()?.entry}>
        <section class="pane" data-testid="about-entry">
          <h3>Research entry</h3>
          <div class="skill-md"><SkillDoc text={entryText(a()!.entry)} /></div>
        </section>
      </Show>
    </article>
  );
}
