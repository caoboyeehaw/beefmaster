// Blend graph helpers shared by the editor: the node catalog (from Rust, `blend_catalog`),
// concrete ports of a node, port typing and compatibility, loop checks, layout constants
// (kept equal to `bm_blend::node_height`) and the values shown on ports.
import { createSignal } from "solid-js";
import { call } from "../lib/backend";
import type { BlendGraph } from "../lib/bindings/BlendGraph";
import type { BlendNode } from "../lib/bindings/BlendNode";
import type { BlendWire } from "../lib/bindings/BlendWire";
import type { NodeKind } from "../lib/bindings/NodeKind";
import type { NodeParam } from "../lib/bindings/NodeParam";
import type { NodeSpec } from "../lib/bindings/NodeSpec";
import type { PortSpec } from "../lib/bindings/PortSpec";
import type { PortType } from "../lib/bindings/PortType";
import type { PortValue } from "../lib/bindings/PortValue";

export const NODE_W = 200;
export const HEAD_H = 28;
export const PORT_H = 20;
export const PARAM_H = 26;
export const PAD_B = 8;

export const GROUPS = ["Sources", "Indicators", "Math", "Compare", "Logic", "Judgment", "Actions"] as const;
/** Theme variable per group (header bar) and per port type (ports and wires). */
export const GROUP_VAR: Record<string, string> = {
  Sources: "--teal", Indicators: "--link", Math: "--dim", Compare: "--gold", Logic: "--green", Judgment: "--coral", Actions: "--red",
};
export const TYPE_VAR: Record<PortType, string> = {
  series: "--link", bool: "--gold", signal: "--coral", text: "--teal", any: "--dim",
};

const [specs, setSpecs] = createSignal<Map<NodeKind, NodeSpec>>(new Map());
export { specs };
let loading: Promise<void> | null = null;
export const loadCatalog = () =>
  (loading ??= call<NodeSpec[]>("blend_catalog").then((c) => { setSpecs(new Map(c.map((s) => [s.kind, s]))); }).catch((e) => { loading = null; throw e; }));
export const spec = (k: NodeKind): NodeSpec | undefined => specs().get(k);

export function num(n: BlendNode, name: string): number {
  const v = n.params[name];
  if (typeof v === "number") return v;
  const d = spec(n.kind)?.params.find((p) => p.name === name)?.default;
  return typeof d === "number" ? d : 0;
}
export function text(n: BlendNode, name: string): string {
  const v = n.params[name];
  if (typeof v === "string") return v;
  const d = spec(n.kind)?.params.find((p) => p.name === name)?.default;
  return typeof d === "string" ? d : "";
}
export const param = (n: BlendNode, name: string): NodeParam => n.params[name] ?? spec(n.kind)?.params.find((p) => p.name === name)?.default ?? 0;

/** Concrete inputs: variadic ones expanded by the node's `n` (same rule as Rust). */
export function inputs(n: BlendNode): PortSpec[] {
  const s = spec(n.kind);
  if (!s) return [];
  const out = [...s.inputs];
  const v = s.variadic;
  if (v) {
    const count = Math.min(v.max, Math.max(v.min, Math.round(num(n, "n"))));
    for (let k = 1; k <= count; k++)
      out.push({ name: `${v.prefix}${k}`, label: `${v.label} ${k}`, ty: v.ty, required: v.prefix === "in" && n.kind !== "priority", default: v.ty === "bool" ? "" : "none" });
  }
  return out;
}
export const outputs = (n: BlendNode): PortSpec[] => spec(n.kind)?.outputs ?? [];

/** Parameters shown on a node: a source's `every` only with the every-N rate. */
export const shownParams = (n: BlendNode) => (spec(n.kind)?.params ?? []).filter((p) => p.name !== "every" || !spec(n.kind)?.rated || text(n, "rate") === "every_n");

export function nodeHeight(n: BlendNode): number {
  const ports = Math.max(inputs(n).length, outputs(n).length);
  const params = shownParams(n).length + (n.kind === "prompt" ? 2 : 0);
  return HEAD_H + PORT_H * ports + PARAM_H * params + PAD_B;
}
export const portY = (k: number) => HEAD_H + PORT_H * k + PORT_H / 2;

export function label(n: BlendNode): string {
  if (n.title.trim()) return n.title.trim();
  const s = spec(n.kind);
  const base = s?.label ?? n.kind;
  const p = (k: string) => fmtNum(num(n, k));
  switch (n.kind) {
    case "sma": case "ema": case "wma": case "rsi": case "atr": case "highest": case "lowest": case "zscore": case "stdev": case "volume_ratio": case "donchian":
      return `${base}(${p("period")})`;
    case "roc": return `${p("period")}-bar return %`;
    case "bollinger": return `Bollinger(${p("period")}, ${p("k")})`;
    case "macd": return `MACD(${p("fast")}, ${p("slow")}, ${p("signal")})`;
    case "constant": return p("value");
    case "delay": return `Delay ${p("bars")}`;
    case "buy": return `BUY ${Math.round(num(n, "weight") * 100)}%`;
    case "sell": return "SELL";
    case "hold": return "HOLD";
    case "output": return "OUTPUT";
    default: return base;
  }
}

export function fmtNum(v: number | null | undefined): string {
  if (v == null || !Number.isFinite(v)) return "n/a";
  if (v === Math.round(v) && Math.abs(v) < 1e9) return String(v);
  return Math.abs(v) >= 100 ? v.toFixed(1) : Math.abs(v) >= 1 ? v.toFixed(2) : v.toFixed(3);
}

/** The type an output carries (a Delay's is the type feeding it). */
export function outType(g: BlendGraph, id: string, port: string): PortType {
  const seen = new Set<string>();
  let [nid, p] = [id, port];
  for (;;) {
    const n = g.nodes.find((x) => x.id === nid);
    if (!n) return "series";
    const t = outputs(n).find((o) => o.name === p)?.ty ?? "series";
    if (t !== "any" || seen.has(nid)) return t === "any" ? "series" : t;
    seen.add(nid);
    const w = g.wires.find((x) => x.to === nid && x.inp === "in");
    if (!w) return "series";
    [nid, p] = [w.from, w.out];
  }
}
export const fits = (from: PortType, to: PortType) => to === "any" || from === to;

/** Would a wire from `from` to `to` close a loop that does not pass through a Delay? */
export function makesLoop(g: BlendGraph, from: string, to: string): boolean {
  if (from === to) return true;
  const kind = new Map(g.nodes.map((n) => [n.id, n.kind]));
  if (kind.get(to) === "delay") return false;
  // Is `from` reachable from `to` along wires (not entering delays)?
  const stack = [to];
  const seen = new Set<string>();
  while (stack.length) {
    const k = stack.pop()!;
    if (k === from) return true;
    if (seen.has(k)) continue;
    seen.add(k);
    for (const w of g.wires) if (w.from === k && kind.get(w.to) !== "delay") stack.push(w.to);
  }
  return false;
}

export function newId(g: BlendGraph, kind: string): string {
  const base = kind.replace(/_/g, "").slice(0, 8);
  const taken = new Set(g.nodes.map((n) => n.id));
  for (let k = 1; ; k++) if (!taken.has(`${base}${k}`)) return `${base}${k}`;
}

export function freshNode(g: BlendGraph, kind: NodeKind, x: number, y: number): BlendNode {
  return { id: newId(g, kind), kind, title: "", params: {}, x: Math.round(x), y: Math.round(y) };
}

export const sameWire = (a: BlendWire, b: BlendWire) => a.from === b.from && a.out === b.out && a.to === b.to && a.inp === b.inp;

/** A port value as short text, and whether it is "lit" (true / an active signal). */
export function showValue(v: PortValue | undefined): { text: string; lit: boolean; cls: string } {
  if (!v) return { text: "", lit: false, cls: "" };
  switch (v.t) {
    case "num": return { text: fmtNum(v.v), lit: false, cls: v.v == null ? "na" : "" };
    case "bool": return { text: v.v ? "true" : "false", lit: v.v, cls: v.v ? "on" : "off" };
    case "signal": {
      const a = v.v.act;
      return { text: a === "buy" ? `BUY ${(v.v.weight * 100).toFixed(1)}%` : a === "sell" ? "SELL" : a === "hold" ? "HOLD" : "none", lit: a != null, cls: a ?? "none" };
    }
    case "text": return { text: v.v ? "“…”" : "", lit: v.v != null, cls: v.v ? "on" : "off" };
  }
}

export const clone = <T,>(x: T): T => JSON.parse(JSON.stringify(x));
