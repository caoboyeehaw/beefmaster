// Readable agent text: light markdown (bold, inline code, bullets, headings) and backtest
// posts as a small strategy-vs-benchmark table built from the post's `data`.
import { For, Show } from "solid-js";
import { num, pct } from "../lib/fmt";
import type { BlackboardPost } from "../lib/types";

type M = { cagr?: number; sharpe?: number; max_drawdown?: number; calmar?: number; trades?: number; win_rate?: number | null };

/** Inline markdown: **bold** and `code`; everything else is plain text (no HTML injection). */
export function Md(props: { text: string }) {
  const lines = () =>
    props.text
      .split("\n")
      .map((l) => l.replace(/^#{1,6}\s+/, "").replace(/^\s*[-*]\s+/, "• "))
      .filter((l, i, a) => l.trim() !== "" || (i > 0 && a[i - 1].trim() !== ""));
  const parts = (l: string) => l.split(/(\*\*[^*]+\*\*|`[^`]+`)/g).filter(Boolean);
  return (
    <For each={lines()}>
      {(l, i) => (
        <>
          <Show when={i() > 0}><br /></Show>
          <For each={parts(l)}>
            {(p) => (p.startsWith("**") ? <b>{p.slice(2, -2)}</b> : p.startsWith("`") ? <code>{p.slice(1, -1)}</code> : p)}
          </For>
        </>
      )}
    </For>
  );
}

function backtestOf(p: BlackboardPost): { strategy: string; symbols: string; m: M; b: M } | null {
  const d = p.data as { request?: { strategy?: string; symbols?: string[] }; result?: { metrics?: M; benchmark_metrics?: M } } | null;
  const m = d?.result?.metrics;
  if (p.kind !== "backtest" || !m) return null;
  return { strategy: d?.request?.strategy ?? "?", symbols: (d?.request?.symbols ?? []).join(", "), m, b: d?.result?.benchmark_metrics ?? {} };
}

export function PostBody(props: { post: BlackboardPost }) {
  const bt = () => backtestOf(props.post);
  return (
    <Show when={bt()} fallback={<div class="post-t"><Md text={props.post.text} /></div>}>
      {(r) => (
        <div class="post-bt" data-testid="post-backtest">
          <div><b>{r().strategy}</b> <span class="dim">on {r().symbols}</span></div>
          <table class="grid mini">
            <thead><tr><th /><th class="r">CAGR</th><th class="r">Sharpe</th><th class="r">Max DD</th><th class="r">Calmar</th><th class="r">Trades</th><th class="r">Win</th></tr></thead>
            <tbody>
              <tr><td>Strategy</td><td class="r">{pct(r().m.cagr, 1)}</td><td class="r">{num(r().m.sharpe)}</td><td class="r">{pct(r().m.max_drawdown, 1)}</td><td class="r">{num(r().m.calmar)}</td><td class="r">{r().m.trades ?? "—"}</td><td class="r">{pct(r().m.win_rate, 0)}</td></tr>
              <tr class="dim"><td>Buy &amp; hold</td><td class="r">{pct(r().b.cagr, 1)}</td><td class="r">{num(r().b.sharpe)}</td><td class="r">{pct(r().b.max_drawdown, 1)}</td><td class="r">{num(r().b.calmar)}</td><td class="r">—</td><td class="r">—</td></tr>
            </tbody>
          </table>
        </div>
      )}
    </Show>
  );
}
