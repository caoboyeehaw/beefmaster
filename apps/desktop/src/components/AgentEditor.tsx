// Add or customize a trading agent: name, animal (100 species), colors, role, pool, chair.
// Centered over a blurred backdrop; saves through add_agent / update_agent.
import { For, Show, createMemo, createSignal, onCleanup, onMount } from "solid-js";
import { call } from "../lib/backend";
import { speciesOf } from "../lib/animals";
import { SPECIES } from "../lib/species";
import { accounts, accountId, blends, loadBlends } from "../lib/store";
import type { AgentInfo } from "../lib/types";
import { AgentSprite } from "./AgentSprite";

export interface RolePreset { role: string; focus: string }

export function AgentEditor(props: { agent?: AgentInfo; presets: RolePreset[]; onClose: (saved: boolean) => void }) {
  const a = props.agent;
  const [name, setName] = createSignal(a?.name ?? "");
  const [animal, setAnimal] = createSignal(a ? speciesOf(a.id, a.animal).id : SPECIES[Math.floor(Math.random() * SPECIES.length)].id);
  const [colors, setColors] = createSignal<string[]>(a?.colors ?? []);
  const [role, setRole] = createSignal(a?.role ?? props.presets[0]?.role ?? "");
  const [focus, setFocus] = createSignal(a?.focus ?? props.presets[0]?.focus ?? "");
  const [pool, setPool] = createSignal(a?.pool ?? accountId());
  const [chair, setChair] = createSignal(a?.chair ?? false);
  const [blend, setBlend] = createSignal(a?.blend ?? "");
  onMount(() => { if (!blends().length) void loadBlends(); });
  const [query, setQuery] = createSignal("");
  const [error, setError] = createSignal("");
  const sp = () => speciesOf("", animal());
  const shown = createMemo(() => { const q = query().trim().toLowerCase(); return q ? SPECIES.filter((s) => s.name.toLowerCase().includes(q)) : SPECIES; });
  const previewId = a?.id ?? "agent-new";
  const color = (i: number) => colors()[i] || (i === 0 ? sp().body : sp().belly);
  const setColor = (i: number, v: string) => { const c = [color(0), color(1)]; c[i] = v; setColors(c); };
  const pickAnimal = (id: string) => { setAnimal(id); setColors([]); if (!name().trim()) setName(speciesOf("", id).name); };

  const save = async () => {
    const patch = { name: name(), animal: animal(), colors: colors(), role: role(), focus: focus(), pool: pool(), chair: chair(), blend: blend() };
    try {
      if (a) await call("update_agent", { id: a.id, patch });
      else await call("add_agent", { agent: patch });
      props.onClose(true);
    } catch (e) {
      setError(String(e));
    }
  };
  onMount(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") props.onClose(false); };
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
  });
  return (
    <div class="chat-modal-bg" data-testid="agent-editor" onMouseDown={(e) => { if (e.target === e.currentTarget) props.onClose(false); }}>
      <div class="agent-ed" role="dialog" aria-label={a ? `Customize ${a.name}` : "New agent"}>
        <div class="agent-ed-h">
          <AgentSprite id={previewId} size={72} animal={animal()} colors={colors()} title={sp().name} />
          <div class="agent-ed-who">
            <b>{a ? `Customize ${a.name}` : "New trading agent"}</b>
            <span class="dim">{sp().name}{a ? ` · ${a.id}` : ""} · Haiku</span>
          </div>
        </div>
        <Show when={error()}><div class="err">{error()}</div></Show>
        <div class="agent-ed-grid">
          <label>Name <input value={name()} maxLength={30} onInput={(e) => setName(e.currentTarget.value)} data-testid="agent-ed-name" /></label>
          <label>Pool
            <select value={pool()} onChange={(e) => setPool(e.currentTarget.value)} data-testid="agent-ed-pool">
              <For each={accounts()}>{(p) => <option value={p.id} selected={p.id === pool()}>{p.label}</option>}</For>
            </select>
          </label>
          <label class="wide" data-tip="A blend is a behavior tree the agent walks every turn; build them in the Blend tab">Follows blend
            <select value={blend()} onChange={(e) => setBlend(e.currentTarget.value)} data-testid="agent-ed-blend">
              <option value="">none (own judgment)</option>
              <For each={blends()}>{(b) => <option value={b.id} selected={b.id === blend()}>{b.name}</option>}</For>
            </select>
          </label>
          <label>Body color <span class="agent-ed-color"><input type="color" value={color(0)} onInput={(e) => setColor(0, e.currentTarget.value)} data-testid="agent-ed-body" /></span></label>
          <label>Belly color <span class="agent-ed-color"><input type="color" value={color(1)} onInput={(e) => setColor(1, e.currentTarget.value)} data-testid="agent-ed-belly" />
            <button class="btn" type="button" disabled={!colors().length} onClick={() => setColors([])} data-tip="Back to this species' usual colors">Reset</button></span>
          </label>
          <label class="wide">Role
            <span class="agent-ed-role">
              <select onChange={(e) => { const p = props.presets[+e.currentTarget.value]; if (p) { setRole(p.role); setFocus(p.focus); } }} data-tip="Fill role and focus from a preset">
                <option value="">preset…</option>
                <For each={props.presets}>{(p, i) => <option value={i()}>{p.role}</option>}</For>
              </select>
              <input value={role()} maxLength={80} onInput={(e) => setRole(e.currentTarget.value)} data-testid="agent-ed-role" />
            </span>
          </label>
          <label class="wide">Focus <textarea rows={2} maxLength={300} value={focus()} onInput={(e) => setFocus(e.currentTarget.value)} /></label>
          <label class="chk wide" data-tip="The chair also runs the ensemble vote into the ensemble pool. Only one agent is chair.">
            <input type="checkbox" checked={chair()} onChange={(e) => setChair(e.currentTarget.checked)} />Chair (runs the ensemble vote)
          </label>
        </div>
        <div class="agent-ed-zoo-h"><b>Animal</b><span class="dim">{SPECIES.length} species, usual colors</span><div class="grow" /><input placeholder="search animals" value={query()} onInput={(e) => setQuery(e.currentTarget.value)} data-testid="agent-ed-search" /></div>
        <div class="agent-ed-zoo" data-testid="agent-ed-zoo">
          <For each={shown()}>
            {(s) => (
              <button class="zoo-cell" classList={{ on: s.id === animal() }} data-tip={s.name} data-testid={`zoo-${s.id}`} onClick={() => pickAnimal(s.id)}>
                <AgentSprite id={`zoo-${s.id}`} size={32} animal={s.id} title={s.name} />
              </button>
            )}
          </For>
        </div>
        <div class="confirm-btns">
          <button class="btn" onClick={() => props.onClose(false)}>Cancel</button>
          <button class="btn primary" onClick={() => void save()} data-testid="agent-ed-save">{a ? "Save" : "Add agent"}</button>
        </div>
      </div>
    </div>
  );
}
