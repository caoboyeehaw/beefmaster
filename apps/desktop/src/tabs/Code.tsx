// Read-only code viewer: the backtester's own source (compiled into the app by bm-backtest),
// with Rust highlighting, a file tree, a jump-to-strategy picker and find.
import { For, Show, createEffect, createMemo, createResource, createSignal, on } from "solid-js";
import { call } from "../lib/backend";
import type { SourceFile } from "../lib/bindings/SourceFile";
import type { StrategySpan } from "../lib/bindings/StrategySpan";
import { toLines, tokenize } from "../lib/rustHighlight";
import { catalog, codeTarget, loadCatalog, setBacktestSeed, setCodeTarget, setTab } from "../lib/store";
import { MicButton } from "../components/MicButton";

export function Code() {
  void loadCatalog();
  const [files] = createResource(() => call<SourceFile[]>("source_files"));
  const [path, setPath] = createSignal("crates/bm-backtest/src/engine.rs");
  const [span, setSpan] = createSignal<StrategySpan | null>(null);
  const [strategy, setStrategy] = createSignal("");
  const [query, setQuery] = createSignal("");
  const [hit, setHit] = createSignal(0);
  const [error, setError] = createSignal("");
  let view!: HTMLDivElement;

  const file = createMemo(() => files()?.find((f) => f.path === path()));
  const lines = createMemo(() => (file() ? toLines(tokenize(file()!.text)) : []));
  const matches = createMemo(() => {
    const q = query().trim().toLowerCase();
    if (!q || !file()) return [] as number[];
    return file()!.text.split("\n").flatMap((l, i) => (l.toLowerCase().includes(q) ? [i + 1] : []));
  });
  const inSpan = (n: number) => { const s = span(); return !!s && s.path === path() && n >= s.start_line && n <= s.end_line; };

  // Put line n a few lines below the top of the viewer.
  const scrollTo = (n: number) => {
    requestAnimationFrame(() => {
      const el = view?.querySelector<HTMLElement>(`[data-line="${n}"]`);
      if (el) view.scrollTop = Math.max(0, el.offsetTop - view.offsetTop - 3 * el.offsetHeight);
    });
  };

  const openStrategy = async (id: string) => {
    setStrategy(id); setError("");
    if (!id) { setSpan(null); return; }
    try {
      const s = await call<StrategySpan>("strategy_source", { id });
      setSpan(s); setPath(s.path); scrollTo(s.start_line);
    } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
  };

  // "View code" hand-off from Research / Backtest.
  createEffect(on(codeTarget, (id) => { if (id) { void openStrategy(id); setCodeTarget(null); } }));
  createEffect(on(matches, (m) => { setHit(0); if (m.length) scrollTo(m[0]); }, { defer: true }));

  const next = (dir: 1 | -1) => {
    const m = matches(); if (!m.length) return;
    const h = (hit() + dir + m.length) % m.length; setHit(h); scrollTo(m[h]);
  };
  const tree = createMemo(() => {
    const groups = new Map<string, SourceFile[]>();
    for (const f of files() ?? []) {
      const dir = f.path.slice(0, f.path.lastIndexOf("/") + 1);
      groups.set(dir, [...(groups.get(dir) ?? []), f]);
    }
    return [...groups.entries()];
  });

  return (
    <div class="tab code" data-testid="view-code">
      <div class="toolbar">
        <label class="inl">Strategy
          <select data-testid="code-strategy" value={strategy()} onChange={(e) => void openStrategy(e.currentTarget.value)}>
            <option value="">(none)</option>
            <For each={catalog()}>{(s) => <option value={s.id} selected={s.id === strategy()}>{s.name}</option>}</For>
          </select>
        </label>
        <Show when={strategy()}>
          <button class="btn" data-testid="code-backtest" onClick={() => { setBacktestSeed(strategy()); setTab("Backtest"); }}>Backtest this</button>
        </Show>
        <label class="inl find">Find
          <input data-testid="code-find" value={query()} placeholder="text in this file" onInput={(e) => setQuery(e.currentTarget.value)}
            onKeyDown={(e) => { if (e.key === "Enter") next(e.shiftKey ? -1 : 1); }} />
          <MicButton testid="code-find-mic" />
        </label>
        <span class="dim small">{query() ? `${matches().length ? hit() + 1 : 0} / ${matches().length}` : ""}</span>
        <Show when={error()}><span class="err inline">{error()}</span></Show>
        <span class="grow" />
        <span class="badge">read-only</span>
      </div>
      <div class="code-grid">
        <nav class="code-tree pane" data-testid="code-tree">
          <For each={tree()}>
            {([dir, fs]) => (
              <>
                <div class="dir">{dir.replace("crates/", "")}</div>
                <For each={fs}>
                  {(f) => (
                    <button classList={{ on: f.path === path() }} data-testid={`code-file-${f.path.split("/").pop()}`} onClick={() => setPath(f.path)} title={f.path}>
                      {f.path.split("/").pop()}<span class="dim">{f.text.split("\n").length}</span>
                    </button>
                  )}
                </For>
              </>
            )}
          </For>
        </nav>
        <section class="code-pane pane">
          <div class="code-crumb"><span>{path()}</span>
            <Show when={span() && span()!.path === path()}><span class="dim">lines {span()!.start_line}–{span()!.end_line}: {strategy()}</span></Show>
          </div>
          <div class="code-view" ref={view} data-testid="code-view">
            <Show when={files.error}><div class="err">{String(files.error)}</div></Show>
            <For each={lines()}>
              {(toks, i) => (
                <div class="cl" data-line={i() + 1} classList={{ hl: inSpan(i() + 1), match: matches()[hit()] === i() + 1 }}>
                  <span class="no">{i() + 1}</span>
                  <span class="tx"><For each={toks}>{(t) => (t.k === "txt" ? t.t : <span class={`s-${t.k}`}>{t.t}</span>)}</For></span>
                </div>
              )}
            </For>
          </div>
        </section>
      </div>
    </div>
  );
}
