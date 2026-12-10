// News: a satellite-style world map of geopolitical headlines (top left), details for the
// clicked country or headline (bottom left), and a Thinkorswim-style market news list (right).
// Feeds refresh on their own intervals (top bar > scheduler).
import { For, Show, createEffect, createMemo, createSignal, on, onCleanup, onMount } from "solid-js";
import { call } from "../lib/backend";
import { createPoll } from "../lib/poll";
import { setSetting, settings, themeKey } from "../lib/settings";
import type { NewsFeed, NewsItem } from "../lib/types";
import { heatAt, heatColors, heatField, heatWord, paintHeat } from "../news/heat";
import { type Country, type Proj, clampProj, countries, countryAt, fit, mapColors, paintBase, paintHighlight, project, unproject, zoomAt } from "../news/worldmap";
import { MicButton } from "../components/MicButton";

// Module-level so the selection survives switching tabs.
const [country, setCountry] = createSignal<string>("");
const [itemId, setItemId] = createSignal<string>("");
const [query, setQuery] = createSignal("");
const [source, setSource] = createSignal("");
const [openError, setOpenError] = createSignal("");

const byId = () => new Map(countries().map((c) => [c.id, c]));

export function ago(sec: number): string {
  if (!sec) return "";
  const m = Math.max(0, Math.round((Date.now() / 1000 - sec) / 60));
  if (m < 60) return `${m}m`;
  if (m < 48 * 60) return `${Math.round(m / 60)}h`;
  return `${Math.round(m / 1440)}d`;
}
const clock = (sec: number) => (sec ? new Date(sec * 1000).toLocaleTimeString("en-US", { hour: "2-digit", minute: "2-digit", hour12: false }) : "");

export function News() {
  const feed = createPoll(() => call<NewsFeed>("news"), 30_000);
  const items = () => feed.data()?.items ?? [];
  const item = createMemo(() => items().find((i) => i.id === itemId()));
  const selectItem = (i: NewsItem) => { setItemId(i.id); if (i.countries[0] && !country()) setCountry(i.countries[0]); };
  return (
    <div class="tab news" data-testid="view-news">
      <div class="news-left">
        <section class="pane news-map-pane">
          <WorldMap items={items()} onItem={(i) => { setItemId(i.id); setCountry(i.countries[0] ?? ""); }} />
        </section>
        <section class="pane news-detail" data-testid="news-detail">
          <Show when={item()} fallback={<CountryReports items={items()} onItem={selectItem} />}>
            {(i) => <Story item={i()} onBack={() => setItemId("")} />}
          </Show>
        </section>
      </div>
      <MarketNews feed={feed.data()} error={feed.error()} onItem={selectItem} />
    </div>
  );
}

function WorldMap(props: { items: NewsItem[]; onItem: (i: NewsItem) => void }) {
  let box!: HTMLDivElement;
  let base!: HTMLCanvasElement;
  let heat!: HTMLCanvasElement;
  let over!: HTMLCanvasElement;
  const [proj, setProj] = createSignal<Proj>(fit(800, 400));
  const [hover, setHover] = createSignal<{ c: Country; x: number; y: number } | null>(null);
  const [popups, setPopups] = createSignal<{ item: NewsItem; born: number }[]>([]);
  const geo = createMemo(() => props.items.filter((i) => i.countries.length && byId().has(i.countries[0])));
  const counts = createMemo(() => {
    const m = new Map<string, number>();
    for (const i of geo()) for (const c of i.countries) m.set(c, (m.get(c) ?? 0) + 1);
    return m;
  });
  // Importance heat map (default on; off leaves the map exactly as it was without it).
  const heatOn = () => settings().newsHeat;
  const field = createMemo(() => {
    const ids = byId();
    return heatField(geo(), (id) => ids.get(id)?.center);
  });

  // Zoom and pan: `proj` is the live view, `world` the whole-world fit, `painted` the view the
  // textured base canvas was last drawn at. Between repaints the base is CSS-scaled to the
  // live view, so wheel and drag stay smooth; it repaints sharp once the view settles. The heat
  // canvas is drawn at the same `painted` view (quarter resolution) and moves with the base.
  let world = fit(800, 400);
  let painted = world;
  let repaint: number | undefined;
  const zoomed = () => proj().k > world.k * 1.001;
  const paintBaseNow = () => {
    const p = proj();
    paintBase(base, p, mapColors(box), window.devicePixelRatio || 1);
    painted = p;
    base.style.transform = heat.style.transform = "";
    paintHeatNow();
  };
  const paintHeatNow = () => {
    if (heatOn() && painted.w) paintHeat(heat, painted, field(), heatColors(box));
  };
  const setView = (p: Proj) => {
    setProj(p);
    const s = p.k / painted.k;
    base.style.transform = heat.style.transform = `translate(${p.ox - painted.ox * s}px, ${p.oy - painted.oy * s}px) scale(${s})`;
    drawOverlay();
    window.clearTimeout(repaint);
    repaint = window.setTimeout(paintBaseNow, 160);
  };
  const resetView = () => setView(world);
  const zoomBy = (f: number, x = proj().w / 2, y = proj().h / 2) => setView(zoomAt(proj(), world, x, y, f));
  const paint = () => {
    const w = box.clientWidth, h = box.clientHeight;
    if (!w || !h) return;
    const dpr = window.devicePixelRatio || 1;
    const prev = proj(), wasZoomed = zoomed();
    world = fit(w, h);
    for (const c of [base, over]) { c.width = Math.round(w * dpr); c.height = Math.round(h * dpr); c.style.width = `${w}px`; c.style.height = `${h}px`; }
    heat.style.width = `${w}px`; heat.style.height = `${h}px`;
    // Keep the zoom across resizes and theme changes, re-clamped to the new box.
    setProj(wasZoomed ? clampProj({ ...prev, w, h }, world) : world);
    paintBaseNow();
    drawOverlay();
  };
  const drawOverlay = () => {
    const ctx = over.getContext("2d");
    if (!ctx) return;
    const dpr = window.devicePixelRatio || 1;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, over.width, over.height);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const cs = getComputedStyle(box);
    const sel = byId().get(country());
    if (sel) paintHighlight(ctx, proj(), sel, cs.getPropertyValue("--coral-hi").trim(), cs.getPropertyValue("--map-select").trim());
    const h = hover()?.c;
    if (h && h.id !== sel?.id) paintHighlight(ctx, proj(), h, cs.getPropertyValue("--cream").trim(), cs.getPropertyValue("--map-hover").trim());
  };

  onMount(() => {
    let t: number | undefined;
    const ro = new ResizeObserver(() => { window.clearTimeout(t); t = window.setTimeout(paint, 120); });
    ro.observe(box);
    onCleanup(() => { ro.disconnect(); window.clearTimeout(t); window.clearTimeout(repaint); });
    // Wheel zooms about the cursor (non-passive, so the page does not scroll).
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      const r = box.getBoundingClientRect();
      zoomBy(Math.exp(-e.deltaY * 0.0015), e.clientX - r.left, e.clientY - r.top);
    };
    box.addEventListener("wheel", wheel, { passive: false });
    onCleanup(() => box.removeEventListener("wheel", wheel));
    // Pop-ups: the feed's newest geo headlines, one every few seconds, each for ~14 s.
    let next = 0;
    let seen = new Set<string>();
    const tick = () => {
      const g = geo();
      if (!g.length) return;
      const now = Date.now();
      const live = popups().filter((p) => now - p.born < 14_000);
      // Skip headlines whose bubble would land on one already showing.
      const clear = (i: NewsItem) => {
        const a = pos(i.countries[0]);
        return !!a && live.every((p) => {
          const b = pos(p.item.countries[0]);
          return p.item.id !== i.id && (!b || Math.abs(a[0] - b[0]) > 260 || Math.abs(a[1] - b[1]) > 90);
        });
      };
      const fresh = g.find((i) => !seen.has(i.id) && clear(i));
      let pick = fresh;
      for (let k = 0; !pick && k < Math.min(g.length, 30); k++) {
        const c = g[next++ % Math.min(g.length, 30)];
        if (clear(c)) pick = c;
      }
      if (!pick) return;
      if (fresh) seen.add(fresh.id);
      if (seen.size > 500) seen = new Set([...seen].slice(-200));
      setPopups([...live, { item: pick, born: now }].slice(-4));
    };
    const iv = window.setInterval(tick, 3500);
    window.setTimeout(tick, 600);
    onCleanup(() => window.clearInterval(iv));
  });
  createEffect(on(themeKey, () => paint(), { defer: true }));
  createEffect(on([country, hover], drawOverlay, { defer: true }));
  createEffect(on([field, heatOn], paintHeatNow, { defer: true }));

  // Drag pans a zoomed map; a drag never counts as a click on a country.
  let drag: { x: number; y: number; p: Proj; moved: boolean } | null = null;
  let dragged = false;
  const onDown = (e: PointerEvent) => {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
    drag = { x: e.clientX, y: e.clientY, p: proj(), moved: false };
    dragged = false;
  };
  const onDrag = (e: PointerEvent) => {
    if (!drag) return;
    const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
    if (!drag.moved && Math.hypot(dx, dy) < 4) return;
    if (!drag.moved) { drag.moved = true; box.setPointerCapture(e.pointerId); box.classList.add("panning"); setHover(null); }
    setView(clampProj({ ...drag.p, ox: drag.p.ox + dx, oy: drag.p.oy + dy }, world));
  };
  const onUp = () => {
    if (drag?.moved) dragged = true;
    drag = null;
    box.classList.remove("panning");
  };

  let raf = 0;
  const onMove = (e: MouseEvent) => {
    if (drag?.moved) return;
    const r = box.getBoundingClientRect();
    const x = e.clientX - r.left, y = e.clientY - r.top;
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(() => {
      const [lon, lat] = unproject(proj(), x, y);
      const c = countryAt(lon, lat);
      setHover(c ? { c, x, y } : null);
    });
  };
  const pos = (id: string) => {
    const c = byId().get(id);
    return c ? project(proj(), c.center[0], c.center[1]) : null;
  };

  return (
    <div
      class="worldmap"
      ref={box}
      data-testid="world-map"
      classList={{ zoomed: zoomed() }}
      onMouseMove={onMove}
      onMouseLeave={() => setHover(null)}
      onPointerDown={onDown}
      onPointerMove={onDrag}
      onPointerUp={onUp}
      onPointerCancel={onUp}
      onDblClick={(e) => {
        const r = box.getBoundingClientRect();
        zoomBy(2, e.clientX - r.left, e.clientY - r.top);
      }}
      onClick={(e) => {
        if (dragged) { dragged = false; return; }
        const r = box.getBoundingClientRect();
        const [lon, lat] = unproject(proj(), e.clientX - r.left, e.clientY - r.top);
        const c = countryAt(lon, lat);
        if (c) { setCountry(c.id); setItemId(""); }
      }}
    >
      <canvas ref={base} class="map-base" />
      <canvas ref={heat} class="map-heat" hidden={!heatOn()} data-testid="map-heat-layer" />
      <canvas ref={over} />
      <div class="map-zoom" onClick={(e) => e.stopPropagation()} onDblClick={(e) => e.stopPropagation()}>
        <button class="btn" classList={{ on: !zoomed() }} onClick={resetView} data-testid="map-world" data-tip="Whole world: reset the zoom">World</button>
        <button class="btn" onClick={() => zoomBy(1.6)} data-testid="map-zoom-in" data-tip="Zoom in (or scroll, or double-click the map)">+</button>
        <button class="btn" onClick={() => zoomBy(1 / 1.6)} data-testid="map-zoom-out" data-tip="Zoom out">−</button>
        <button class="btn" classList={{ on: heatOn() }} onClick={() => setSetting("newsHeat", !heatOn())} data-testid="map-heat" data-tip="Heat map of news importance: each placed headline glows at its country by severity, fading over a day. Off shows the plain map">Heat map</button>
        <Show when={zoomed()}><span class="dim">{(proj().k / world.k).toFixed(1)}×</span></Show>
      </div>
      <For each={[...counts().entries()]}>
        {([id, n]) => {
          const p = () => pos(id);
          return (
            <Show when={p()}>
              <span
                class="map-pin"
                classList={{ on: country() === id }}
                style={{ left: `${p()![0]}px`, top: `${p()![1]}px`, "--r": `${Math.min(14, 5 + Math.log2(n) * 2.2)}px` }}
              />
            </Show>
          );
        }}
      </For>
      <For each={popups()}>
        {(pp) => {
          const p = () => pos(pp.item.countries[0]);
          return (
            <Show when={p()}>
              <button
                class="map-pop"
                classList={{ flip: p()![1] < 90, left: p()![0] > proj().w - 260 }}
                style={{ left: `${p()![0]}px`, top: `${p()![1]}px` }}
                onClick={(e) => { e.stopPropagation(); props.onItem(pp.item); }}
                data-testid="map-popup"
              >
                <span class="dim">{pp.item.source} · {ago(pp.item.published)}</span>
                <b>{pp.item.title}</b>
                <Severity value={pp.item.severity} />
              </button>
            </Show>
          );
        }}
      </For>
      <Show when={hover()}>
        {(h) => (
          <div class="map-hover" style={{ left: `${h().x + 14}px`, top: `${h().y + 10}px` }}>
            <b>{h().c.name}</b>
            <span class="dim">{counts().get(h().c.id) ?? 0} reports · click for details</span>
            <Show when={heatOn()}>
              <span class="dim">importance heat: {heatWord(heatAt(field(), ...unproject(proj(), h().x, h().y)))}</span>
            </Show>
          </div>
        )}
      </Show>
      <div class="map-legend dim">{geo().length} placed headlines · {counts().size} countries</div>
      <Show when={heatOn()}>
        <div class="map-heat-legend dim" data-testid="map-heat-legend" data-tip="Headline importance summed by place: severity 0 to 10, halved for every day of age">
          <span>low</span><i /><span>high importance</span>
        </div>
      </Show>
    </div>
  );
}

function CountryReports(props: { items: NewsItem[]; onItem: (i: NewsItem) => void }) {
  const c = () => byId().get(country());
  const list = () => props.items.filter((i) => i.countries.includes(country()));
  return (
    <Show
      when={c()}
      fallback={
        <div class="dim news-empty">Click a country on the map, a pop-up, or a headline on the right to see the full report here.</div>
      }
    >
      <div class="news-detail-h">
        <h3>{c()!.name}</h3>
        <span class="dim">{list().length} recent reports</span>
        <div class="grow" />
        <button class="btn" onClick={() => setCountry("")} data-tip="Clear the country selection">Clear</button>
      </div>
      <Show when={list().length} fallback={<div class="dim">No headline names {c()!.name} right now.</div>}>
        <div class="news-rows" data-testid="country-reports">
          <For each={list()}>{(i) => <Row item={i} onClick={() => props.onItem(i)} />}</For>
        </div>
      </Show>
    </Show>
  );
}

function Story(props: { item: NewsItem; onBack: () => void }) {
  const i = () => props.item;
  const open = () => call("open_url", { url: i().link }).then(() => setOpenError(""), (e) => setOpenError(String(e)));
  return (
    <article class="news-story" data-testid="news-story">
      <div class="news-detail-h">
        <button class="btn" onClick={props.onBack} data-tip="Back to the country's reports">Back</button>
        <span class="dim">{i().source} · {new Date(i().published * 1000).toLocaleString()} ({ago(i().published)} ago)</span>
      </div>
      <h2>{i().title}</h2>
      <Show when={i().summary}><p>{i().summary}</p></Show>
      <div class="chips">
        <For each={i().countries}>
          {(id) => <button class="chip" onClick={() => { setCountry(id); props.onBack(); }} data-tip="Show this country's reports">{byId().get(id)?.name ?? id}</button>}
        </For>
        <For each={i().tickers}>{(t) => <span class="chip tk">{t}</span>}</For>
        <span class="badge">{i().kind}</span>
        <Severity value={i().severity} wide />
      </div>
      <div class="row">
        <button class="btn" onClick={() => void open()} data-testid="open-article" data-tip="Open the full article in your browser">Open article</button>
        <span class="dim url">{(() => { try { return new URL(i().link).hostname; } catch { return ""; } })()}</span>
      </div>
      <Show when={openError()}><div class="err">{openError()}</div></Show>
    </article>
  );
}

function Row(props: { item: NewsItem; onClick: () => void }) {
  return (
    <button class="news-row" classList={{ on: itemId() === props.item.id }} onClick={props.onClick} data-testid={`news-${props.item.id}`}>
      <span class="t">{clock(props.item.published)}</span>
      <span class="src">{props.item.source.replace(" (Yahoo)", "")}</span>
      <span class="hl">{props.item.title}</span>
      <Show when={props.item.tickers.length}><span class="tks">{props.item.tickers.slice(0, 3).join(" ")}</span></Show>
    </button>
  );
}

function MarketNews(props: { feed: NewsFeed | undefined; error: string; onItem: (i: NewsItem) => void }) {
  const sources = createMemo(() => [...new Set((props.feed?.items ?? []).map((i) => i.source.replace(/.* \(Yahoo\)$/, "Yahoo Finance")))].sort());
  const list = createMemo(() => {
    const q = query().trim().toLowerCase();
    return (props.feed?.items ?? []).filter((i) => {
      const src = i.source.replace(/.* \(Yahoo\)$/, "Yahoo Finance");
      if (source() ? src !== source() : i.kind !== "markets") return false;
      if (!q) return true;
      return i.title.toLowerCase().includes(q) || i.tickers.some((t) => t.toLowerCase() === q) || i.source.toLowerCase().includes(q);
    });
  });
  return (
    <aside class="pane news-markets" data-testid="market-news">
      <div class="news-detail-h">
        <h3>Market news</h3>
        <div class="grow" />
        <span class="dim" data-tip="When the newest feed was fetched; each source refreshes on its own interval">
          {props.feed?.fetched_at ? `updated ${ago(props.feed.fetched_at)} ago` : "loading…"}
        </span>
      </div>
      <div class="news-filters">
        <input type="search" placeholder="Symbol or keyword" value={query()} onInput={(e) => setQuery(e.currentTarget.value)} data-testid="news-search" data-tip="Filter by ticker (exact) or words in the headline" />
        <MicButton testid="news-mic" />
        <select value={source()} onChange={(e) => setSource(e.currentTarget.value)} data-testid="news-source" data-tip="Market feeds only, or one source (world feeds included)">
          <option value="">Market feeds</option>
          <For each={sources()}>{(s) => <option value={s}>{s}</option>}</For>
        </select>
      </div>
      <Show when={props.error}><div class="err">{props.error}</div></Show>
      <Show when={props.feed?.errors.length}><div class="dim news-errs" data-tip={props.feed!.errors.join("\n")}>{props.feed!.errors.length} feed(s) failed; showing the last good headlines</div></Show>
      <div class="news-rows" data-testid="market-news-rows">
        <For each={list()}>{(i) => <Row item={i} onClick={() => props.onItem(i)} />}</For>
      </div>
    </aside>
  );
}

/** Severity 0..10 as a bar from blue (routine) to red (critical). Scored by rules in the
 *  backend (keywords, casualty counts, big moves, how many sources carry it), never a model. */
function Severity(props: { value: number; wide?: boolean }) {
  const v = () => Math.max(0, Math.min(10, props.value ?? 0));
  return (
    <span class="sev" classList={{ wide: !!props.wide }} style={{ "--sev": v() }} data-testid="severity" data-tip="Severity 0 to 10, scored automatically from the headline: conflict, disaster and casualty words, big market moves, and how many sources carry the story">
      <span class="sev-track"><i style={{ width: `${Math.max(4, v() * 10)}%` }} /></span>
      <span class="sev-n">{v()}</span>
    </span>
  );
}
