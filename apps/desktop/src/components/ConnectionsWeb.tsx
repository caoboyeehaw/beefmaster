// Connection web: what the app is plugged into (broker, database, Alpaca paper, market data,
// agents, Claude CLI and account, ...), drawn as a spider web around the app hub. Missing
// links are dashed red and listed with the fix. Data: `connections` (crates/bm-app/src/connections.rs).
import { For, Show, createMemo, createSignal } from "solid-js";
import { call } from "../lib/backend";
import type { Link } from "../lib/bindings/Link";
import { createPoll } from "../lib/poll";

const W = 900, H = 300, CX = W / 2, CY = H / 2;
const RINGS = [[0, 0], [190, 88], [340, 122]] as const; // ellipse radii per depth
const nodeW = (label: string) => Math.max(84, label.length * 7.4 + 22);
const STATE_LABEL: Record<Link["state"], string> = { ok: "connected", warn: "caveat", missing: "missing", off: "off" };

interface Placed { l: Link; x: number; y: number; depth: number; angle: number }

/** Hub in the middle; children on ring 1 evenly; grandchildren fanned around their parent. */
function layout(links: Link[]): Placed[] {
  const kids = (id: string) => links.filter((l) => l.parent === id && l.id !== id);
  const out: Placed[] = [];
  const at = (l: Link, depth: number, angle: number) => {
    const [rx, ry] = RINGS[Math.min(depth, 2)];
    out.push({ l, depth, angle, x: CX + rx * Math.cos(angle), y: CY + ry * Math.sin(angle) });
  };
  const hub = links.find((l) => !l.parent) ?? links[0];
  if (!hub) return out;
  at(hub, 0, 0);
  // Each hub child owns a wedge; its descendants (DFS order) spread across the wedge,
  // one angle each, with radius by depth, so no two boxes share a spoke.
  const ring1 = kids(hub.id);
  const wedge = (2 * Math.PI) / Math.max(1, ring1.length);
  const seen = new Set([hub.id]);
  ring1.forEach((c, i) => {
    const a = -Math.PI / 2 + i * wedge;
    at(c, 1, a);
    seen.add(c.id);
    const desc: [Link, number][] = [];
    const walk = (p: Link, depth: number) => kids(p.id).forEach((k) => { if (!seen.has(k.id)) { seen.add(k.id); desc.push([k, depth]); walk(k, depth + 1); } });
    walk(c, 2);
    desc.forEach(([k, depth], j) => {
      const ka = desc.length === 1 ? a : a - wedge * 0.4 + (wedge * 0.8 * j) / (desc.length - 1);
      at(k, depth, ka);
    });
  });
  // Anything orphaned (unknown parent) still shows, on the outer ring.
  links.filter((l) => !seen.has(l.id)).forEach((l, i) => at(l, 2, Math.PI / 2 + i * 0.3));
  for (const p of out) if (p.depth > 2) {
    p.x = CX + (RINGS[2][0] + 40 * (p.depth - 2)) * Math.cos(p.angle);
    p.y = CY + (RINGS[2][1] + 22 * (p.depth - 2)) * Math.sin(p.angle);
  }
  // Keep every box inside the frame.
  for (const p of out) {
    const half = nodeW(p.l.label) / 2 + 6;
    p.x = Math.min(W - half, Math.max(half, p.x));
    p.y = Math.min(H - 18, Math.max(18, p.y));
  }
  return out;
}

export function ConnectionsWeb() {
  const [refreshing, setRefreshing] = createSignal(false);
  const [sel, setSel] = createSignal<string | null>(null);
  const conns = createPoll(() => call<Link[]>("connections"), 30000);
  const placed = createMemo(() => layout(conns.data() ?? []));
  const byId = createMemo(() => new Map(placed().map((p) => [p.l.id, p])));
  const problems = createMemo(() => (conns.data() ?? []).filter((l) => l.state === "missing" || l.state === "off" || l.state === "warn"));
  const selected = () => (conns.data() ?? []).find((l) => l.id === sel());
  const refresh = async () => {
    setRefreshing(true);
    try { await call("connections", { refresh: true }); await conns.reload(); } finally { setRefreshing(false); }
  };
  const missing = () => problems().filter((l) => l.state === "missing").length;

  return (
    <section class="pane conn" data-testid="connections" style={{ "grid-area": "conn" }}>
      <h3>
        Connections
        <span class="dim"> {conns.data() ? (missing() ? `${missing()} missing` : "all linked") : ""}</span>
        <span class="grow" />
        <button class="btn" data-testid="connections-refresh" disabled={refreshing()} onClick={() => void refresh()}>{refreshing() ? "checking" : "Recheck"}</button>
      </h3>
      <Show when={conns.error()}><div class="err">{conns.error()}</div></Show>
      <div class="conn-body">
        <svg class="conn-web" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="xMidYMid meet" data-testid="connections-web">
          {/* the web itself: rings and spokes */}
          <For each={[0.33, 0.66, 1, 1.25]}>
            {(k) => <ellipse class="web-ring" cx={CX} cy={CY} rx={RINGS[2][0] * k} ry={RINGS[2][1] * k} />}
          </For>
          <For each={Array.from({ length: 16 }, (_, i) => (i * Math.PI) / 8)}>
            {(a) => <line class="web-spoke" x1={CX} y1={CY} x2={CX + RINGS[2][0] * 1.3 * Math.cos(a)} y2={CY + RINGS[2][1] * 1.3 * Math.sin(a)} />}
          </For>
          <For each={placed().filter((p) => p.l.parent)}>
            {(p) => {
              const par = () => byId().get(p.l.parent);
              return (
                <Show when={par()}>
                  <line class={`edge e-${p.l.state}`} x1={par()!.x} y1={par()!.y} x2={p.x} y2={p.y} />
                </Show>
              );
            }}
          </For>
          <For each={placed()}>
            {(p) => {
              const w = () => nodeW(p.l.label);
              return (
                <g class={`node n-${p.l.state}`} classList={{ sel: sel() === p.l.id, hub: p.depth === 0 }} transform={`translate(${p.x} ${p.y})`}
                  onClick={() => setSel(sel() === p.l.id ? null : p.l.id)} data-testid={`conn-${p.l.id}`}>
                  <title>{`${p.l.label}: ${STATE_LABEL[p.l.state]}. ${p.l.detail}`}</title>
                  <rect x={-w() / 2} y={-12} width={w()} height={24} />
                  <rect class="dot" x={-w() / 2 + 7} y={-3.5} width={7} height={7} />
                  <text x={-w() / 2 + 20} y={4.5}>{p.l.label}</text>
                </g>
              );
            }}
          </For>
        </svg>
        <div class="conn-side">
          <Show when={selected()} fallback={
            <>
              <div class="conn-legend">
                <span><i class="dot-ok" />connected</span><span><i class="dot-warn" />caveat</span>
                <span><i class="dot-missing" />missing</span><span><i class="dot-off" />off</span>
              </div>
              <For each={problems()} fallback={<div class="dim small">Everything is linked.</div>}>
                {(l) => (
                  <button class={`conn-item s-${l.state}`} onClick={() => setSel(l.id)} data-testid={`conn-problem-${l.id}`}>
                    <b>{l.label}</b> <span class="dim">{l.detail}</span>
                  </button>
                )}
              </For>
            </>
          }>
            {(l) => (
              <div class="conn-detail" data-testid="conn-detail">
                <div class="conn-dh"><b>{l().label}</b><span class={`badge st-${l().state}`}>{STATE_LABEL[l().state]}</span></div>
                <div>{l().detail}</div>
                <Show when={l().fix}><div class="conn-fix"><span class="dim">Fix: </span>{l().fix}</div></Show>
                <button class="btn" onClick={() => setSel(null)}>Back</button>
              </div>
            )}
          </Show>
        </div>
      </div>
    </section>
  );
}
