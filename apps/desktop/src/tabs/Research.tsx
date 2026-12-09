// The strategy catalog. Left: every strategy, searchable and filterable. Right: the selected
// strategy's about page: what it is, what the lab concluded, the sources it was built from,
// and its research entry.
import { For, Show, createMemo, createSignal, onMount } from "solid-js";
import { call } from "../lib/backend";
import { catalog, catalogError, loadCatalog, setBacktestSeed, setTab, viewCode } from "../lib/store";
import type { StrategyAbout, StrategyInfo } from "../lib/types";
import { Rating, openLabDoc } from "./Lab";
import { SkillDoc } from "./Profiles";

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

/** "15/36" beats buy-and-hold in at least half the symbols. */
const beatsHalf = (a?: StrategyAbout) => {
  const [n, d] = (a?.lab?.beats_bh ?? "0/0").split("/").map(Number);
  return d > 0 && n * 2 >= d;
};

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
    return q ? [...hits].sort((x, y) => named(x) - named(y)) : hits;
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
          <input
            class="cat-search"
            type="search"
            placeholder="Search strategies, authors, sources"
            value={query()}
            onInput={(e) => setQuery(e.currentTarget.value)}
            data-testid="catalog-search"
          />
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
          <div class="dim cat-count">{list().length} of {catalog().length}</div>
          <div class="cat-items">
            <For each={list()}>
              {(s) => {
                const a = () => about()[s.id];
                return (
                  <button
                    class="cat-item"
                    classList={{ on: current()?.id === s.id }}
                    onClick={() => setSelected(s.id)}
                    data-testid={`card-${s.id}`}
                  >
                    <span class="txt">
                      <b>{s.name}</b>
                      <span class="dim">{s.id}</span>
                    </span>
                    <span class="tags">
                      <Show when={a()?.evidence}><span class="badge">{a()!.evidence}</span></Show>
                      <span class="badge">{s.category}</span>
                      <Show when={a()?.lab}>
                        <span class="num" classList={{ up: beatsHalf(a()), down: a()!.lab!.oos_sharpe < 0 }}>
                          {a()!.lab!.oos_sharpe.toFixed(2)}
                        </span>
                      </Show>
                    </span>
                  </button>
                );
              }}
            </For>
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
              <div class="stat"><span class="dim">OOS Sharpe (median)</span><b>{l().oos_sharpe.toFixed(2)}</b></div>
              <div class="stat"><span class="dim">Buy-and-hold Sharpe</span><b>{l().bh_sharpe.toFixed(2)}</b></div>
              <div class="stat"><span class="dim">Beats buy-and-hold</span><b>{l().beats_bh}</b></div>
              <div class="stat"><span class="dim">OOS max drawdown</span><b>{l().oos_maxdd} <span class="dim">vs {l().bh_maxdd}</span></b></div>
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
                <span class="dim">{d.author_name}</span>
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
