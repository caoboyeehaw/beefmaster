// The blend graph editor: an infinite canvas of square nodes with typed ports and curved
// wires. Pan (drag empty space, middle mouse), zoom (wheel, toward the cursor), box select
// (shift+drag), drag groups, wire by dragging output -> input (invalid targets dim; dropping
// on empty space opens the palette filtered to nodes that fit and wires the new one), comment
// frames, copy/paste/duplicate, undo/redo, a minimap and live values on every port.
import { For, Index, Show, createEffect, createMemo, createSignal, on, onCleanup, onMount } from "solid-js";
import type { BlendFrame } from "../lib/bindings/BlendFrame";
import type { BlendGraph } from "../lib/bindings/BlendGraph";
import type { BlendIssue } from "../lib/bindings/BlendIssue";
import type { BlendNode } from "../lib/bindings/BlendNode";
import type { BlendWire } from "../lib/bindings/BlendWire";
import type { NodeKind } from "../lib/bindings/NodeKind";
import type { NodeParamSpec } from "../lib/bindings/NodeParamSpec";
import type { NodeSpec } from "../lib/bindings/NodeSpec";
import type { PortSpec } from "../lib/bindings/PortSpec";
import type { PortType } from "../lib/bindings/PortType";
import type { PortValue } from "../lib/bindings/PortValue";
import {
  GROUPS, GROUP_VAR, NODE_W, TYPE_VAR, clone, fits, fmtNum, freshNode, inputs, label, nodeHeight, num, outType, outputs, portY, sameWire, showValue, shownParams, spec, specs, text,
} from "./model";

export type CanvasProps = {
  /** Changes when another blend opens: resets history and fits the view. */
  key: string;
  graph: BlendGraph;
  /** Mutate the graph in place (a Solid store producer). */
  edit: (f: (g: BlendGraph) => void) => void;
  /** Replace the whole graph (undo, redo). */
  replace: (g: BlendGraph) => void;
  values: { [port: string]: PortValue | undefined };
  sparks: { [port: string]: (number | null)[] | undefined };
  issues: BlendIssue[];
  /** Node ids that decided today. */
  path: string[];
};

type Wiring = {
  /** Forward: from an output, looking for an input. Reverse: from an input, looking for an output. */
  dir: "out" | "in";
  node: string;
  port: string;
  ty: PortType;
  /** Pointer in world coordinates. */
  x: number;
  y: number;
  /** Nodes a wire to/from would close a loop with. */
  loops: Set<string>;
  done: boolean;
};
type Palette = { sx: number; sy: number; wx: number; wy: number; wiring: Wiring | null };
type Clip = { nodes: BlendNode[]; wires: BlendWire[] };
let clipboard: Clip | null = null;

const wirePath = (x1: number, y1: number, x2: number, y2: number) => {
  const dx = Math.max(40, Math.abs(x2 - x1) / 2);
  return `M${x1},${y1} C${x1 + dx},${y1} ${x2 - dx},${y2} ${x2},${y2}`;
};
const isField = (t: EventTarget | null) => t instanceof HTMLElement && !!t.closest("input, textarea, select, button, .bg-palette");

export function GraphCanvas(p: CanvasProps) {
  let vp!: HTMLDivElement;
  let mini!: HTMLCanvasElement;
  const [pan, setPan] = createSignal({ x: 40, y: 40 });
  const [zoom, setZoom] = createSignal(1);
  const [sel, setSel] = createSignal<Set<string>>(new Set());
  const [selFrame, setSelFrame] = createSignal<string | null>(null);
  const [selWire, setSelWire] = createSignal<number | null>(null);
  const [wiring, setWiring] = createSignal<Wiring | null>(null);
  const [box, setBox] = createSignal<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  const [palette, setPalette] = createSignal<Palette | null>(null);
  const [editTitle, setEditTitle] = createSignal<string | null>(null);
  let mouse = { x: 0, y: 0 };
  let undo: string[] = [];
  let redo: string[] = [];
  const [hist, setHist] = createSignal(0); // bumps so the buttons re-read the stacks

  const snap = () => {
    undo.push(JSON.stringify(p.graph));
    if (undo.length > 200) undo.shift();
    redo = [];
    setHist((h) => h + 1);
  };
  const doUndo = () => {
    const prev = undo.pop();
    if (!prev) return;
    redo.push(JSON.stringify(p.graph));
    p.replace(JSON.parse(prev));
    setSel(new Set<string>()); setSelWire(null); setHist((h) => h + 1);
  };
  const doRedo = () => {
    const next = redo.pop();
    if (!next) return;
    undo.push(JSON.stringify(p.graph));
    p.replace(JSON.parse(next));
    setSel(new Set<string>()); setSelWire(null); setHist((h) => h + 1);
  };

  const byId = createMemo(() => new Map(p.graph.nodes.map((n) => [n.id, n])));
  const inWire = createMemo(() => new Map(p.graph.wires.map((w) => [`${w.to}.${w.inp}`, w])));
  const nodeIssues = createMemo(() => {
    const m = new Map<string, string[]>();
    for (const i of p.issues) if (i.node) m.set(i.node, [...(m.get(i.node) ?? []), i.msg]);
    return m;
  });
  const wireIssues = createMemo(() => new Set(p.issues.filter((i) => i.wire != null).map((i) => i.wire!)));
  const onPath = createMemo(() => new Set(p.path));

  const rect = () => vp.getBoundingClientRect();
  const toWorld = (cx: number, cy: number) => {
    const r = rect();
    return { x: (cx - r.left - pan().x) / zoom(), y: (cy - r.top - pan().y) / zoom() };
  };

  // ------------------------------------------------------------------ view
  const fit = () => {
    const ns = p.graph.nodes;
    if (!ns.length || !vp) return;
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const n of ns) {
      x0 = Math.min(x0, n.x); y0 = Math.min(y0, n.y);
      x1 = Math.max(x1, n.x + NODE_W); y1 = Math.max(y1, n.y + nodeHeight(n));
    }
    for (const f of p.graph.frames) {
      x0 = Math.min(x0, f.x); y0 = Math.min(y0, f.y); x1 = Math.max(x1, f.x + f.w); y1 = Math.max(y1, f.y + f.h);
    }
    const r = rect();
    const z = Math.max(0.2, Math.min(1.1, (r.width - 60) / (x1 - x0), (r.height - 60) / (y1 - y0)));
    setZoom(z);
    setPan({ x: (r.width - (x1 - x0) * z) / 2 - x0 * z, y: (r.height - (y1 - y0) * z) / 2 - y0 * z });
  };
  const zoomAt = (cx: number, cy: number, z: number) => {
    const r = rect();
    const nz = Math.max(0.2, Math.min(2.5, z));
    const wx = (cx - r.left - pan().x) / zoom();
    const wy = (cy - r.top - pan().y) / zoom();
    setZoom(nz);
    setPan({ x: cx - r.left - wx * nz, y: cy - r.top - wy * nz });
  };
  createEffect(on(() => p.key, () => {
    undo = []; redo = []; setHist((h) => h + 1);
    setSel(new Set<string>()); setSelWire(null); setSelFrame(null); setPalette(null);
    requestAnimationFrame(fit);
  }));

  // ------------------------------------------------------------------ drags
  const drag = (move: (e: MouseEvent) => void, up?: (e: MouseEvent) => void) => {
    const mm = (e: MouseEvent) => move(e);
    const mu = (e: MouseEvent) => {
      window.removeEventListener("mousemove", mm);
      window.removeEventListener("mouseup", mu);
      up?.(e);
    };
    window.addEventListener("mousemove", mm);
    window.addEventListener("mouseup", mu);
  };

  const onBgDown = (e: MouseEvent) => {
    if (isField(e.target)) return;
    vp.focus({ preventScroll: true });
    setPalette(null);
    const onEmpty = !(e.target as HTMLElement).closest(".bg-node, .bg-frame-head, .bg-frame-grip, .bg-mini, .bg-tools, path.bg-wire-hit");
    if (e.button === 1 || (e.button === 0 && onEmpty && !e.shiftKey)) {
      // Pan.
      e.preventDefault();
      if (e.button === 0) { setSel(new Set<string>()); setSelWire(null); setSelFrame(null); }
      const start = { x: e.clientX, y: e.clientY, px: pan().x, py: pan().y };
      vp.classList.add("panning");
      drag((m) => setPan({ x: start.px + m.clientX - start.x, y: start.py + m.clientY - start.y }), () => vp.classList.remove("panning"));
    } else if (e.button === 0 && onEmpty && e.shiftKey) {
      // Box select.
      e.preventDefault();
      const r = rect();
      const b = { x0: e.clientX - r.left, y0: e.clientY - r.top, x1: e.clientX - r.left, y1: e.clientY - r.top };
      setBox(b);
      const base = new Set(sel());
      drag((m) => {
        const nb = { ...b, x1: m.clientX - r.left, y1: m.clientY - r.top };
        setBox(nb);
        const [ax, bx] = [Math.min(nb.x0, nb.x1), Math.max(nb.x0, nb.x1)].map((v) => (v - pan().x) / zoom());
        const [ay, by] = [Math.min(nb.y0, nb.y1), Math.max(nb.y0, nb.y1)].map((v) => (v - pan().y) / zoom());
        const s = new Set(base);
        for (const n of p.graph.nodes) if (n.x < bx && n.x + NODE_W > ax && n.y < by && n.y + nodeHeight(n) > ay) s.add(n.id);
        setSel(s);
      }, () => setBox(null));
    }
  };

  const onNodeDown = (e: MouseEvent, n: BlendNode) => {
    if (e.button !== 0 || isField(e.target)) return;
    e.stopPropagation();
    vp.focus({ preventScroll: true });
    setSelWire(null); setSelFrame(null); setPalette(null);
    let s = sel();
    if (e.shiftKey || e.ctrlKey || e.metaKey) {
      s = new Set(s);
      if (s.has(n.id)) { s.delete(n.id); setSel(s); return; }
      s.add(n.id);
    } else if (!s.has(n.id)) s = new Set([n.id]);
    setSel(s);
    const start = { x: e.clientX, y: e.clientY };
    const orig = new Map(p.graph.nodes.filter((x) => s.has(x.id)).map((x) => [x.id, { x: x.x, y: x.y }]));
    let moved = false;
    drag((m) => {
      const dx = (m.clientX - start.x) / zoom();
      const dy = (m.clientY - start.y) / zoom();
      if (!moved && Math.abs(dx) + Math.abs(dy) < 3) return;
      if (!moved) { snap(); moved = true; }
      p.edit((g) => { for (const x of g.nodes) { const o = orig.get(x.id); if (o) { x.x = Math.round(o.x + dx); x.y = Math.round(o.y + dy); } } });
    });
  };

  // Ancestors (nodes that reach `id`) and descendants, for loop checks while wiring.
  const reach = (id: string, dir: "up" | "down") => {
    const kind = new Map(p.graph.nodes.map((n) => [n.id, n.kind]));
    const out = new Set<string>([id]);
    const stack = [id];
    while (stack.length) {
      const k = stack.pop()!;
      for (const w of p.graph.wires) {
        if (dir === "up" && w.to === k && kind.get(k) !== "delay" && !out.has(w.from)) { out.add(w.from); stack.push(w.from); }
        if (dir === "down" && w.from === k && kind.get(w.to) !== "delay" && !out.has(w.to)) { out.add(w.to); stack.push(w.to); }
      }
    }
    return out;
  };

  const connect = (from: string, out: string, to: string, inp: string) => {
    const g = p.graph;
    const fn = byId().get(from);
    const tn = byId().get(to);
    if (!fn || !tn) return false;
    const ip = inputs(tn).find((x) => x.name === inp);
    if (!ip || !fits(outType(g, from, out), ip.ty)) return false;
    if (from === to || (tn.kind !== "delay" && reach(from, "up").has(to))) return false;
    snap();
    p.edit((gg) => {
      gg.wires = gg.wires.filter((w) => !(w.to === to && w.inp === inp));
      gg.wires.push({ from, out, to, inp });
    });
    return true;
  };

  const startWire = (e: MouseEvent, n: BlendNode, port: PortSpec, dir: "out" | "in") => {
    if (e.button !== 0) return;
    e.stopPropagation();
    e.preventDefault();
    let w: Wiring;
    if (dir === "in") {
      const existing = inWire().get(`${n.id}.${port.name}`);
      if (existing) {
        // Pick the wire up by its end: it becomes a drag from its source.
        snap();
        p.edit((g) => { g.wires = g.wires.filter((x) => !sameWire(x, existing)); });
        const src = byId().get(existing.from)!;
        w = { dir: "out", node: src.id, port: existing.out, ty: outType(p.graph, src.id, existing.out), ...toWorld(e.clientX, e.clientY), loops: reach(src.id, "up"), done: false };
      } else {
        w = { dir: "in", node: n.id, port: port.name, ty: port.ty, ...toWorld(e.clientX, e.clientY), loops: n.kind === "delay" ? new Set() : reach(n.id, "down"), done: false };
      }
    } else {
      w = { dir: "out", node: n.id, port: port.name, ty: outType(p.graph, n.id, port.name), ...toWorld(e.clientX, e.clientY), loops: reach(n.id, "up"), done: false };
    }
    setWiring(w);
    drag(
      (m) => setWiring((c) => c && { ...c, ...toWorld(m.clientX, m.clientY) }),
      (m) => {
        const c = wiring();
        setWiring(null);
        if (!c || c.done) return;
        const r = rect();
        if (m.clientX < r.left || m.clientX > r.right || m.clientY < r.top || m.clientY > r.bottom) return;
        // Dropped on empty space: offer the nodes that fit, and wire the one picked.
        const wpos = toWorld(m.clientX, m.clientY);
        setPalette({ sx: m.clientX - r.left, sy: m.clientY - r.top, wx: wpos.x, wy: wpos.y, wiring: c });
      },
    );
  };

  const endWireOn = (e: MouseEvent, n: BlendNode, port: PortSpec, dir: "out" | "in") => {
    const c = wiring();
    if (!c || c.dir === dir) return;
    e.stopPropagation();
    c.done = true;
    if (c.dir === "out") connect(c.node, c.port, n.id, port.name);
    else connect(n.id, port.name, c.node, c.port);
  };

  /** Can the wire being drawn end on this port? `null` when not wiring. */
  const canEnd = (n: BlendNode, port: PortSpec, dir: "out" | "in"): boolean | null => {
    const c = wiring();
    if (!c) return null;
    if (c.dir === dir) return false;
    if (dir === "in") return n.id !== c.node && fits(c.ty, port.ty) && (n.kind === "delay" || !c.loops.has(n.id));
    const target = byId().get(c.node);
    return n.id !== c.node && fits(outType(p.graph, n.id, port.name), c.ty) && (target?.kind === "delay" || !c.loops.has(n.id));
  };

  const onFrameDown = (e: MouseEvent, f: BlendFrame, resize: boolean) => {
    if (e.button !== 0 || isField(e.target)) return;
    e.stopPropagation();
    vp.focus({ preventScroll: true });
    setSelFrame(f.id); setSel(new Set<string>()); setSelWire(null);
    const start = { x: e.clientX, y: e.clientY, fx: f.x, fy: f.y, fw: f.w, fh: f.h };
    // Nodes inside the frame move with it.
    const inside = new Map(p.graph.nodes.filter((n) => n.x >= f.x && n.y >= f.y && n.x + NODE_W <= f.x + f.w && n.y <= f.y + f.h).map((n) => [n.id, { x: n.x, y: n.y }]));
    let moved = false;
    drag((m) => {
      const dx = (m.clientX - start.x) / zoom();
      const dy = (m.clientY - start.y) / zoom();
      if (!moved) { snap(); moved = true; }
      p.edit((g) => {
        const ff = g.frames.find((x) => x.id === f.id);
        if (!ff) return;
        if (resize) {
          ff.w = Math.max(120, Math.round(start.fw + dx));
          ff.h = Math.max(60, Math.round(start.fh + dy));
        } else {
          ff.x = Math.round(start.fx + dx); ff.y = Math.round(start.fy + dy);
          for (const n of g.nodes) { const o = inside.get(n.id); if (o) { n.x = Math.round(o.x + dx); n.y = Math.round(o.y + dy); } }
        }
      });
    });
  };

  // ------------------------------------------------------------------ editing
  const addNode = (kind: NodeKind, wx: number, wy: number, w: Wiring | null) => {
    snap();
    const n = freshNode(p.graph, kind, wx, wy);
    if (kind === "prompt" && w?.dir === "out" && w.ty !== "bool") n.params.n = 1;
    let wire: BlendWire | null = null;
    if (w) {
      if (w.dir === "out") {
        const k = inputs(n).findIndex((ip) => fits(w.ty, ip.ty) && (ip.ty !== "any" || w.ty !== "bool" || kind !== "prompt"));
        const ip = k >= 0 ? inputs(n)[k] : inputs(n).find((x) => fits(w.ty, x.ty));
        if (ip) {
          wire = { from: w.node, out: w.port, to: n.id, inp: ip.name };
          n.y = Math.round(wy - portY(inputs(n).indexOf(ip)));
        }
      } else {
        const k = outputs(n).findIndex((op) => fits(op.ty, w.ty) || (op.ty === "any" && w.ty !== "signal"));
        if (k >= 0) {
          wire = { from: n.id, out: outputs(n)[k].name, to: w.node, inp: w.port };
          n.x = Math.round(wx - NODE_W);
          n.y = Math.round(wy - portY(k));
        }
      }
    }
    p.edit((g) => {
      g.nodes.push(n);
      if (wire) {
        g.wires = g.wires.filter((x) => !(x.to === wire!.to && x.inp === wire!.inp));
        g.wires.push(wire);
      }
    });
    setSel(new Set([n.id]));
    setPalette(null);
    vp.focus({ preventScroll: true });
  };

  const setParam = (id: string, name: string, v: number | string) => {
    p.edit((g) => {
      const n = g.nodes.find((x) => x.id === id);
      if (!n) return;
      n.params[name] = v;
      if (name === "n") {
        // Fewer variadic inputs: drop wires to ports that went away.
        const names = new Set(inputs(n).map((x) => x.name));
        g.wires = g.wires.filter((w) => w.to !== id || names.has(w.inp));
      }
    });
  };

  const deleteSelection = () => {
    const s = sel();
    const wi = selWire();
    const fr = selFrame();
    if (!s.size && wi == null && !fr) return;
    snap();
    p.edit((g) => {
      if (s.size) {
        g.nodes = g.nodes.filter((n) => !s.has(n.id));
        g.wires = g.wires.filter((w) => !s.has(w.from) && !s.has(w.to));
      }
      if (wi != null && !s.size) g.wires = g.wires.filter((_, k) => k !== wi);
      if (fr) g.frames = g.frames.filter((f) => f.id !== fr);
    });
    setSel(new Set<string>()); setSelWire(null); setSelFrame(null);
  };

  const copy = () => {
    const s = sel();
    if (!s.size) return;
    clipboard = {
      nodes: clone(p.graph.nodes.filter((n) => s.has(n.id))),
      wires: clone(p.graph.wires.filter((w) => s.has(w.from) && s.has(w.to))),
    };
  };
  const paste = (at?: { x: number; y: number }) => {
    if (!clipboard?.nodes.length) return;
    snap();
    const c = clone(clipboard);
    const x0 = Math.min(...c.nodes.map((n) => n.x));
    const y0 = Math.min(...c.nodes.map((n) => n.y));
    const off = at ? { x: at.x - x0, y: at.y - y0 } : { x: 40, y: 40 };
    const ids = new Map<string, string>();
    p.edit((g) => {
      for (const n of c.nodes) {
        const fresh = freshNode(g, n.kind, n.x + off.x, n.y + off.y);
        ids.set(n.id, fresh.id);
        g.nodes.push({ ...n, id: fresh.id, x: fresh.x, y: fresh.y });
      }
      for (const w of c.wires) g.wires.push({ ...w, from: ids.get(w.from)!, to: ids.get(w.to)! });
    });
    setSel(new Set(ids.values()));
  };
  const addFrame = () => {
    snap();
    const s = p.graph.nodes.filter((n) => sel().has(n.id));
    const id = `f${Date.now().toString(36)}`;
    let f: BlendFrame;
    if (s.length) {
      const x0 = Math.min(...s.map((n) => n.x)) - 16;
      const y0 = Math.min(...s.map((n) => n.y)) - 40;
      const x1 = Math.max(...s.map((n) => n.x + NODE_W)) + 16;
      const y1 = Math.max(...s.map((n) => n.y + nodeHeight(n))) + 16;
      f = { id, title: "Comment", x: x0, y: y0, w: x1 - x0, h: y1 - y0, color: "teal" };
    } else {
      const c = toWorld(rect().left + rect().width / 2, rect().top + rect().height / 2);
      f = { id, title: "Comment", x: Math.round(c.x - 160), y: Math.round(c.y - 90), w: 320, h: 180, color: "teal" };
    }
    p.edit((g) => { g.frames.push(f); });
    setSelFrame(id);
    setEditTitle(`frame:${id}`);
  };

  const onKey = (e: KeyboardEvent) => {
    if (isField(e.target)) return;
    const k = e.key.toLowerCase();
    const mod = e.ctrlKey || e.metaKey;
    if (k === "delete" || k === "backspace") { e.preventDefault(); deleteSelection(); }
    else if (mod && k === "z" && !e.shiftKey) { e.preventDefault(); doUndo(); }
    else if (mod && (k === "y" || (k === "z" && e.shiftKey))) { e.preventDefault(); doRedo(); }
    else if (mod && k === "c") { e.preventDefault(); copy(); }
    else if (mod && k === "v") { e.preventDefault(); paste(toWorld(mouse.x, mouse.y)); }
    else if (mod && k === "d") { e.preventDefault(); copy(); paste(); }
    else if (mod && k === "a") { e.preventDefault(); setSel(new Set(p.graph.nodes.map((n) => n.id))); }
    else if (k === " ") { e.preventDefault(); openPalette(mouse.x, mouse.y); }
    else if (k === "f") { e.preventDefault(); fit(); }
    else if (k === "escape") { setPalette(null); setSel(new Set<string>()); setSelWire(null); setSelFrame(null); }
  };
  const openPalette = (cx: number, cy: number) => {
    const r = rect();
    const x = Math.min(Math.max(cx, r.left + 10), r.right - 10);
    const y = Math.min(Math.max(cy, r.top + 10), r.bottom - 10);
    const w = toWorld(x, y);
    setPalette({ sx: x - r.left, sy: y - r.top, wx: w.x, wy: w.y, wiring: null });
  };

  const onWheel = (e: WheelEvent) => {
    if ((e.target as HTMLElement).closest(".bg-palette")) return;
    e.preventDefault();
    zoomAt(e.clientX, e.clientY, zoom() * Math.exp(-e.deltaY * 0.0015));
  };
  onMount(() => {
    vp.addEventListener("wheel", onWheel, { passive: false });
    const mm = (e: MouseEvent) => { mouse = { x: e.clientX, y: e.clientY }; };
    vp.addEventListener("mousemove", mm);
    onCleanup(() => { vp.removeEventListener("wheel", onWheel); vp.removeEventListener("mousemove", mm); });
  });

  // ------------------------------------------------------------------ minimap
  const MW = 200, MH = 130;
  const miniView = createMemo(() => {
    const ns = p.graph.nodes;
    let [x0, y0, x1, y1] = [0, 0, 400, 300];
    if (ns.length) {
      x0 = Math.min(...ns.map((n) => n.x)); y0 = Math.min(...ns.map((n) => n.y));
      x1 = Math.max(...ns.map((n) => n.x + NODE_W)); y1 = Math.max(...ns.map((n) => n.y + nodeHeight(n)));
    }
    const pad = 80;
    [x0, y0, x1, y1] = [x0 - pad, y0 - pad, x1 + pad, y1 + pad];
    const s = Math.min(MW / (x1 - x0), MH / (y1 - y0));
    return { x0, y0, s };
  });
  const [themeTick, setThemeTick] = createSignal(0);
  onMount(() => {
    const mo = new MutationObserver(() => setThemeTick((t) => t + 1));
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "style", "class"] });
    onCleanup(() => mo.disconnect());
  });
  createEffect(() => {
    themeTick();
    const ctx = mini?.getContext("2d");
    if (!ctx) return;
    const css = getComputedStyle(vp);
    const v = (name: string) => css.getPropertyValue(name).trim() || "#888";
    const { x0, y0, s } = miniView();
    ctx.clearRect(0, 0, MW, MH);
    ctx.fillStyle = v("--panel");
    ctx.fillRect(0, 0, MW, MH);
    for (const n of p.graph.nodes) {
      const g = spec(n.kind)?.group ?? "Math";
      ctx.fillStyle = v(GROUP_VAR[g] ?? "--dim");
      ctx.fillRect((n.x - x0) * s, (n.y - y0) * s, Math.max(2, NODE_W * s), Math.max(2, nodeHeight(n) * s));
    }
    if (vp) {
      const r = vp.getBoundingClientRect();
      ctx.strokeStyle = v("--cream");
      ctx.lineWidth = 1;
      ctx.strokeRect((-pan().x / zoom() - x0) * s, (-pan().y / zoom() - y0) * s, (r.width / zoom()) * s, (r.height / zoom()) * s);
    }
  });
  const onMiniDown = (e: MouseEvent) => {
    e.stopPropagation();
    e.preventDefault();
    const go = (m: MouseEvent) => {
      const b = mini.getBoundingClientRect();
      const { x0, y0, s } = miniView();
      const wx = (m.clientX - b.left) / s + x0;
      const wy = (m.clientY - b.top) / s + y0;
      const r = rect();
      setPan({ x: r.width / 2 - wx * zoom(), y: r.height / 2 - wy * zoom() });
    };
    go(e);
    drag(go);
  };

  // ------------------------------------------------------------------ views
  const anchor = (n: BlendNode, port: string, dir: "in" | "out") => {
    const list = dir === "in" ? inputs(n) : outputs(n);
    const k = Math.max(0, list.findIndex((x) => x.name === port));
    return { x: dir === "in" ? n.x : n.x + NODE_W, y: n.y + portY(k) };
  };

  const Wire = (w: () => BlendWire, i: () => number) => {
    const d = createMemo(() => {
      const f = byId().get(w().from);
      const t = byId().get(w().to);
      if (!f || !t) return "";
      const a = anchor(f, w().out, "out");
      const b = anchor(t, w().inp, "in");
      return wirePath(a.x, a.y, b.x, b.y);
    });
    const ty = () => outType(p.graph, w().from, w().out);
    const v = () => showValue(p.values[`${w().from}.${w().out}`]);
    return (
      <g class={`bg-wire t-${ty()}`} classList={{ lit: v().lit, off: (ty() === "bool" || ty() === "signal") && !v().lit && v().text !== "", err: wireIssues().has(i()), sel: selWire() === i() }}
        style={{ "--pc": `var(${TYPE_VAR[ty()]})` }}>
        <path class="bg-wire-line" d={d()} />
        <path class="bg-wire-hit" d={d()} data-testid={`bl-wire-${w().from}-${w().to}`}
          onMouseDown={(e) => { if (e.button !== 0) return; e.stopPropagation(); vp.focus({ preventScroll: true }); setSelWire(i()); setSel(new Set<string>()); setSelFrame(null); }} />
      </g>
    );
  };

  const Spark = (q: { data: (number | null)[] | undefined; ty: PortType }) => {
    const pts = createMemo(() => {
      const d = q.data ?? [];
      const xs = d.filter((v): v is number => v != null);
      if (xs.length < 2) return "";
      const lo = Math.min(...xs), hi = Math.max(...xs);
      const span = hi - lo || 1;
      return d.map((v, k) => (v == null ? null : `${(k / (d.length - 1)) * 54 + 1},${13 - ((v - lo) / span) * 11}`)).filter(Boolean).join(" ");
    });
    return <Show when={pts()}><svg class="bg-spark" width="56" height="14" data-testid="bl-spark"><polyline points={pts()} /></svg></Show>;
  };

  const ParamRow = (q: { n: BlendNode; ps: NodeParamSpec }) => {
    const n = () => q.n;
    const ps = q.ps;
    const tid = `bl-${n().id}-${ps.name}`;
    if (ps.kind.type === "choice") {
      const opts = ps.kind.options;
      return (
        <label class="bg-param">
          <span>{ps.label}</span>
          <select value={text(n(), ps.name)} data-testid={tid} onFocus={snap} onChange={(e) => setParam(n().id, ps.name, e.currentTarget.value)}>
            <For each={opts}>{(o) => <option value={o} selected={o === text(n(), ps.name)}>{o.replace("_", " ")}</option>}</For>
          </select>
        </label>
      );
    }
    if (ps.kind.type === "text") {
      const big = n().kind === "prompt" && ps.name === "text";
      const max = ps.kind.max;
      return (
        <label class="bg-param" classList={{ big }}>
          <span>{ps.label}</span>
          {big
            ? <textarea maxLength={max} value={text(n(), ps.name)} data-testid={tid} onFocus={snap} onInput={(e) => setParam(n().id, ps.name, e.currentTarget.value)} />
            : <input maxLength={max} value={text(n(), ps.name)} data-testid={tid} onFocus={snap} onInput={(e) => setParam(n().id, ps.name, e.currentTarget.value)} />}
        </label>
      );
    }
    const k = ps.kind;
    const pct = (n().kind === "buy" && ps.name === "weight");
    return (
      <label class="bg-param">
        <span>{pct ? "Weight %" : ps.label}</span>
        <input type="number" step={pct ? 5 : k.step || "any"} min={pct ? 0 : k.min} max={pct ? 100 : k.max}
          value={pct ? Math.round(num(n(), ps.name) * 100) : num(n(), ps.name)} data-testid={tid} onFocus={snap}
          onInput={(e) => { const v = Number(e.currentTarget.value); if (e.currentTarget.value !== "" && Number.isFinite(v)) setParam(n().id, ps.name, pct ? v / 100 : v); }} />
      </label>
    );
  };

  const NodeBox = (q: { n: BlendNode }) => {
    const n = () => q.n;
    const s = (): NodeSpec | undefined => spec(n().kind);
    const ins = () => inputs(n());
    const outs = () => outputs(n());
    const rows = () => Math.max(ins().length, outs().length);
    const errs = () => nodeIssues().get(n().id);
    const first = () => outs()[0];
    const firstVal = () => (first() ? showValue(p.values[`${n().id}.${first()!.name}`]) : { lit: false, text: "", cls: "" });
    const rate = () => (s()?.rated && text(n(), "rate") !== "daily" ? (text(n(), "rate") === "every_n" ? `every ${fmtNum(num(n(), "every"))}` : text(n(), "rate")) : "");
    const editing = () => editTitle() === n().id;
    return (
      <div class={`bg-node k-${n().kind}`} data-testid={`bl-node-${n().id}`}
        classList={{ sel: sel().has(n().id), err: !!errs(), path: onPath().has(n().id), lit: firstVal().lit }}
        style={{ left: `${n().x}px`, top: `${n().y}px`, width: `${NODE_W}px`, height: `${nodeHeight(n())}px`, "--gc": `var(${GROUP_VAR[s()?.group ?? "Math"]})` }}
        onMouseDown={(e) => onNodeDown(e, n())}>
        <div class="bg-head" data-tip={s()?.help} onDblClick={() => setEditTitle(n().id)}>
          <Show when={editing()} fallback={<span class="bg-title">{label(n())}</span>}>
            <input class="bg-title-in" value={n().title} placeholder={s()?.label} maxLength={60} ref={(el) => requestAnimationFrame(() => el.focus())}
              onFocus={snap} onInput={(e) => { const v = e.currentTarget.value; p.edit((g) => { const x = g.nodes.find((y) => y.id === n().id); if (x) x.title = v; }); }}
              onBlur={() => setEditTitle(null)} onKeyDown={(e) => { if (e.key === "Enter" || e.key === "Escape") e.currentTarget.blur(); }} />
          </Show>
          <Show when={rate()}><span class="bg-rate" data-tip="Information rate: the source only takes a new value on these bars and holds it between">{rate()}</span></Show>
          <Show when={first() && (first()!.ty === "series" || first()!.ty === "bool") && !editing()}>
            <Spark data={p.sparks[`${n().id}.${first()!.name}`]} ty={first()!.ty} />
          </Show>
          <Show when={errs()}><span class="bg-bang" data-tip={errs()!.join("\n")} data-testid={`bl-err-${n().id}`}>!</span></Show>
        </div>
        <div class="bg-ports">
          <Index each={Array.from({ length: rows() })}>{(_, k) => {
            const ip = () => ins()[k];
            const op = () => outs()[k];
            const inVal = () => {
              const w = ip() && inWire().get(`${n().id}.${ip()!.name}`);
              return w ? showValue(p.values[`${w.from}.${w.out}`]) : null;
            };
            const outVal = () => (op() ? showValue(p.values[`${n().id}.${op()!.name}`]) : null);
            const otype = () => (op() ? outType(p.graph, n().id, op()!.name) : "series");
            return (
              <div class="bg-row">
                <Show when={ip()}>{(q2) => {
                  const ok = () => canEnd(n(), q2(), "in");
                  const wired = () => inWire().has(`${n().id}.${q2().name}`);
                  return (
                    <span class={`bg-port in t-${q2().ty}`} classList={{ ok: ok() === true, no: ok() === false, wired: wired(), need: q2().required && !wired() }}
                      style={{ "--pc": `var(${TYPE_VAR[q2().ty]})` }} data-testid={`bl-in-${n().id}-${q2().name}`}
                      data-tip={`${q2().label}: ${q2().ty}${q2().required ? " (required)" : q2().default ? ` (unwired reads ${q2().default})` : ""}`}
                      onMouseDown={(e) => startWire(e, n(), q2(), "in")} onMouseUp={(e) => endWireOn(e, n(), q2(), "in")}>
                      <i class="bg-dot" classList={{ lit: !!inVal()?.lit }} />
                      <span class="bg-pl">{q2().label}</span>
                      <Show when={inVal()} fallback={<Show when={!wired() && q2().default && q2().default !== "none"}><span class="bg-pv dflt">{q2().default === "value" ? fmtNum(num(n(), "value")) : q2().default === "weight param" ? "" : q2().default.replace(" param", "")}</span></Show>}>
                        {(v) => <span class={`bg-pv ${v().cls}`}>{v().text}</span>}
                      </Show>
                    </span>
                  );
                }}</Show>
                <Show when={op()}>{(q2) => {
                  const ok = () => canEnd(n(), q2(), "out");
                  return (
                    <span class={`bg-port out t-${otype()}`} classList={{ ok: ok() === true, no: ok() === false }}
                      style={{ "--pc": `var(${TYPE_VAR[otype()]})` }} data-testid={`bl-out-${n().id}-${q2().name}`}
                      data-tip={`${q2().label}: ${otype()}`}
                      onMouseDown={(e) => startWire(e, n(), q2(), "out")} onMouseUp={(e) => endWireOn(e, n(), q2(), "out")}>
                      <Show when={outVal()}>{(v) => <span class={`bg-pv ${v().cls}`} data-testid={`bl-val-${n().id}-${q2().name}`}>{v().text}</span>}</Show>
                      <span class="bg-pl">{q2().label}</span>
                      <i class="bg-dot" classList={{ lit: !!outVal()?.lit }} />
                    </span>
                  );
                }}</Show>
              </div>
            );
          }}</Index>
        </div>
        <div class="bg-params">
          <For each={shownParams(n())}>{(ps) => <ParamRow n={n()} ps={ps} />}</For>
        </div>
      </div>
    );
  };

  const Frame = (q: { f: BlendFrame }) => {
    const f = () => q.f;
    const editing = () => editTitle() === `frame:${f().id}`;
    return (
      <div class="bg-frame" classList={{ sel: selFrame() === f().id }} data-testid={`bl-frame-${f().id}`}
        style={{ left: `${f().x}px`, top: `${f().y}px`, width: `${f().w}px`, height: `${f().h}px`, "--fc": `var(--${f().color || "teal"})` }}>
        <div class="bg-frame-head" onMouseDown={(e) => onFrameDown(e, f(), false)} onDblClick={() => setEditTitle(`frame:${f().id}`)}>
          <Show when={editing()} fallback={<span>{f().title}</span>}>
            <input value={f().title} maxLength={300} ref={(el) => requestAnimationFrame(() => { el.focus(); el.select(); })} onFocus={snap}
              onInput={(e) => { const v = e.currentTarget.value; p.edit((g) => { const x = g.frames.find((y) => y.id === f().id); if (x) x.title = v; }); }}
              onBlur={() => setEditTitle(null)} onKeyDown={(e) => { if (e.key === "Enter" || e.key === "Escape") e.currentTarget.blur(); }} />
          </Show>
          <Show when={selFrame() === f().id}>
            <span class="bg-frame-colors">
              <For each={["teal", "gold", "coral", "green", "red", "link", "dim"]}>{(c) => (
                <button class="bg-swatch" style={{ background: `var(--${c})` }} data-tip={c}
                  onMouseDown={(e) => e.stopPropagation()} onClick={() => { snap(); p.edit((g) => { const x = g.frames.find((y) => y.id === f().id); if (x) x.color = c; }); }} />
              )}</For>
            </span>
          </Show>
        </div>
        <div class="bg-frame-grip" onMouseDown={(e) => onFrameDown(e, f(), true)} />
      </div>
    );
  };

  const PaletteView = (q: { pal: Palette }) => {
    const [filter, setFilter] = createSignal("");
    const [hi, setHi] = createSignal(0);
    const w = q.pal.wiring;
    const fitsWire = (s: NodeSpec) => {
      if (!w) return true;
      const probe = freshNode({ nodes: [], wires: [], frames: [] }, s.kind, 0, 0);
      if (s.variadic) probe.params.n = Math.max(1, s.variadic.min);
      if (w.dir === "out") return inputs(probe).some((ip) => fits(w.ty, ip.ty));
      return outputs(probe).some((op) => fits(op.ty, w.ty) || (op.ty === "any" && w.ty !== "signal"));
    };
    const list = createMemo(() => {
      const f = filter().trim().toLowerCase();
      const all = [...specs().values()].filter(fitsWire).filter((s) => !f || `${s.label} ${s.kind} ${s.group} ${s.help}`.toLowerCase().includes(f));
      return GROUPS.flatMap((g) => all.filter((s) => s.group === g));
    });
    const pick = (s: NodeSpec) => addNode(s.kind, q.pal.wx, q.pal.wy, w);
    const r = () => vp.getBoundingClientRect();
    const left = () => Math.min(q.pal.sx, r().width - 290);
    const top = () => Math.min(q.pal.sy, r().height - 380);
    return (
      <div class="bg-palette" data-testid="bl-palette" style={{ left: `${Math.max(4, left())}px`, top: `${Math.max(4, top())}px` }} onMouseDown={(e) => e.stopPropagation()}>
        <input placeholder={w ? `nodes that take ${w.dir === "out" ? "a" : "give a"} ${w.ty}…` : "search nodes…"} value={filter()} data-testid="bl-palette-search"
          ref={(el) => requestAnimationFrame(() => el.focus())}
          onInput={(e) => { setFilter(e.currentTarget.value); setHi(0); }}
          onKeyDown={(e) => {
            if (e.key === "Escape") { setPalette(null); vp.focus(); }
            else if (e.key === "ArrowDown") { e.preventDefault(); setHi((h) => Math.min(h + 1, list().length - 1)); }
            else if (e.key === "ArrowUp") { e.preventDefault(); setHi((h) => Math.max(h - 1, 0)); }
            else if (e.key === "Enter" && list()[hi()]) pick(list()[hi()]);
          }} />
        <div class="bg-pal-list">
          <For each={list()} fallback={<div class="dim small">no node fits</div>}>{(s, k) => (
            <>
              <Show when={k() === 0 || list()[k() - 1].group !== s.group}><div class="bg-pal-group" style={{ color: `var(${GROUP_VAR[s.group]})` }}>{s.group}</div></Show>
              <button class="bg-pal-item" classList={{ hi: k() === hi() }} data-testid={`bl-pal-${s.kind}`} onMouseEnter={() => setHi(k())} onClick={() => pick(s)}>
                <b>{s.label}</b><span class="dim small">{s.help}</span>
              </button>
            </>
          )}</For>
        </div>
      </div>
    );
  };

  const temp = () => {
    const c = wiring();
    if (!c) return "";
    const n = byId().get(c.node);
    if (!n) return "";
    const a = anchor(n, c.port, c.dir === "out" ? "out" : "in");
    return c.dir === "out" ? wirePath(a.x, a.y, c.x, c.y) : wirePath(c.x, c.y, a.x, a.y);
  };
  const grid = () => {
    const g = 20 * zoom();
    const at = `${pan().x}px ${pan().y}px`;
    return { "background-size": `${g}px ${g}px, ${g * 5}px ${g * 5}px, ${g * 5}px ${g * 5}px`, "background-position": `${pan().x - g / 2}px ${pan().y - g / 2}px, ${at}, ${at}` };
  };

  return (
    <div class="bg-canvas" ref={vp} tabIndex={0} data-testid="blend-canvas" classList={{ wiring: !!wiring() }} style={grid()}
      onMouseDown={onBgDown} onKeyDown={onKey}
      onContextMenu={(e) => { e.preventDefault(); if (!isField(e.target)) openPalette(e.clientX, e.clientY); }}>
      <div class="bg-world" style={{ transform: `translate(${pan().x}px, ${pan().y}px) scale(${zoom()})` }}>
        <For each={p.graph.frames}>{(f) => <Frame f={f} />}</For>
        <svg class="bg-wires" width="1" height="1">
          <Index each={p.graph.wires}>{(w, i) => Wire(w, () => i)}</Index>
          <Show when={wiring()}>{(c) => <path class="bg-wire-temp" d={temp()} style={{ stroke: `var(${TYPE_VAR[c().ty]})` }} />}</Show>
        </svg>
        <For each={p.graph.nodes}>{(n) => <NodeBox n={n} />}</For>
      </div>
      <Show when={box()}>{(b) => <div class="bg-box" style={{ left: `${Math.min(b().x0, b().x1)}px`, top: `${Math.min(b().y0, b().y1)}px`, width: `${Math.abs(b().x1 - b().x0)}px`, height: `${Math.abs(b().y1 - b().y0)}px` }} />}</Show>
      <Show when={!p.graph.nodes.length}><div class="bg-empty dim">Right-click or press Space to add a node</div></Show>
      <div class="bg-tools" onMouseDown={(e) => e.stopPropagation()}>
        <button class="btn" data-testid="bl-add-node" data-tip="Add a node (right-click or Space on the canvas)" onClick={() => { const r = rect(); openPalette(r.left + 60, r.top + 50); }}>+ Node</button>
        <button class="btn" data-testid="bl-add-frame" data-tip="Comment frame around the selection" onClick={addFrame}>+ Frame</button>
        <button class="icon-btn" data-testid="bl-undo" data-tip="Undo (Ctrl+Z)" disabled={(hist(), !undo.length)} onClick={doUndo}>↶</button>
        <button class="icon-btn" data-testid="bl-redo" data-tip="Redo (Ctrl+Y)" disabled={(hist(), !redo.length)} onClick={doRedo}>↷</button>
        <button class="icon-btn" data-tip="Zoom out" onClick={() => { const r = rect(); zoomAt(r.left + r.width / 2, r.top + r.height / 2, zoom() / 1.2); }}>−</button>
        <span class="bg-zoom dim small">{Math.round(zoom() * 100)}%</span>
        <button class="icon-btn" data-tip="Zoom in" onClick={() => { const r = rect(); zoomAt(r.left + r.width / 2, r.top + r.height / 2, zoom() * 1.2); }}>+</button>
        <button class="btn" data-testid="bl-fit" data-tip="Fit the graph in view (F)" onClick={fit}>Fit</button>
      </div>
      <div class="bg-keys dim small">drag empty: pan · shift+drag: select · wheel: zoom · Space: add · Del · Ctrl+C/V/D/Z/Y</div>
      <canvas class="bg-mini" ref={mini} width={MW} height={MH} data-testid="bl-minimap" onMouseDown={onMiniDown} />
      <Show when={palette()}>{(pal) => <PaletteView pal={pal()} />}</Show>
    </div>
  );
}

