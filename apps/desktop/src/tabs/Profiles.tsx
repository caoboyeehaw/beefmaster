// Agent profiles: every agent of both crews as a profile page. Portrait, specialties, the
// skill file it works from (its CLAUDE.md), context usage, track record and contributions.
import { For, Show, createMemo, createSignal } from "solid-js";
import { AgentSprite } from "../components/AgentSprite";
import { Md } from "../components/PostBody";
import { call } from "../lib/backend";
import { compact, dateStr } from "../lib/fmt";
import { createPoll } from "../lib/poll";
import type { AgentProfile } from "../lib/types";
import { Rating, openLabDoc } from "./Lab";

// Module-level so the open profile survives switching tabs.
const [selected, setSelected] = createSignal("research-1");

const TEAMS: [AgentProfile["team"], string][] = [
  ["research", "Research crew"],
  ["trading", "Trading crew"],
];

export function Profiles() {
  const profiles = createPoll(() => call<AgentProfile[]>("agent_profiles"), 5000);
  const current = createMemo(() => profiles.data()?.find((p) => p.id === selected()) ?? profiles.data()?.[0]);
  return (
    <div class="tab profiles" data-testid="view-profiles">
      <aside class="prof-list" data-testid="profile-list">
        <Show when={profiles.error()}><div class="err">{profiles.error()}</div></Show>
        <For each={TEAMS}>
          {([team, label]) => (
            <>
              <h3>{label}</h3>
              <For each={(profiles.data() ?? []).filter((p) => p.team === team)}>
                {(p) => (
                  <button class="prof-item" classList={{ on: current()?.id === p.id, off: !p.enabled }} data-testid={`profile-${p.id}`} onClick={() => setSelected(p.id)}>
                    <AgentSprite id={p.id} size={40} />
                    <span class="txt"><b>{p.name}</b><span class="dim">{p.role}</span></span>
                    <span class={`badge st-${p.enabled ? p.status : "disabled"}`}>{p.enabled ? p.status : "disabled"}</span>
                  </button>
                )}
              </For>
            </>
          )}
        </For>
      </aside>
      <Show when={current()} fallback={<div class="empty">{profiles.error() ? "profiles unavailable" : "loading profiles…"}</div>}>
        {(p) => <Page p={p()} />}
      </Show>
    </div>
  );
}

function Page(props: { p: AgentProfile }) {
  const p = () => props.p;
  const ctxPct = () => Math.min(100, (p().context_tokens / Math.max(1, p().context_cap)) * 100);
  return (
    <section class="prof-page" data-testid="profile-page">
      <header class="prof-head pane">
        <AgentSprite id={p().id} size={96} title={p().name} />
        <div class="prof-id">
          <h2>{p().name} <Show when={p().lead}><span class="badge lead">lead</span></Show></h2>
          <div class="dim">{p().role}</div>
          <div class="row">
            <span class="badge">{p().team === "research" ? "research crew" : "trading crew"}</span>
            <span class="badge">{p().effort ? `${p().model} / ${p().effort}` : p().model}</span>
            <span class={`badge st-${p().enabled ? p().status : "disabled"}`}>{p().enabled ? p().status : "disabled"}</span>
          </div>
          <div class="chips" data-testid="profile-specialties">
            <For each={p().specialties}>{(s) => <span class="chip">{s}</span>}</For>
          </div>
        </div>
        <div class="prof-usage">
          <div class="meter-l"><span>Context (latest turn)</span><span>{compact(p().context_tokens)} / {compact(p().context_cap)}</span></div>
          <div class="meter" data-testid="profile-context"><i classList={{ hot: ctxPct() > 80 }} style={{ width: `${ctxPct()}%` }} /></div>
          <div class="meter-l"><span>{p().tokens_label}</span><span>{compact(p().tokens)}</span></div>
        </div>
      </header>

      <section class="pane">
        <h3>Track record</h3>
        <div class="prof-stats" data-testid="profile-stats">
          <For each={p().stats}>{(s) => <div class="stat"><span class="dim">{s.label}</span><b>{s.value}</b></div>}</For>
        </div>
      </section>

      <div class="prof-cols">
        <section class="pane">
          <h3>Skill file (CLAUDE.md)</h3>
          <div class="skill-md" data-testid="profile-skill"><SkillDoc text={p().skill} /></div>
        </section>
        <section class="pane">
          <h3>Contributions ({p().contributions.length})</h3>
          <div class="feed" data-testid="profile-contributions">
            <For each={p().contributions} fallback={<div class="empty">nothing yet: {p().team === "research" ? "run a research round in the Lab" : "run a cycle in Agents"}</div>}>
              {(c) => (
                <div class="contrib">
                  <div class="post-h">
                    <span class={`kind k-${c.kind}`}>{c.kind === "doc" ? "sheet" : c.kind === "review" ? "reviewed" : c.kind}</span>
                    <span class="dim">{dateStr(c.at)}</span>
                    <Show when={c.rating != null}><Rating value={c.rating} /></Show>
                  </div>
                  <Show when={c.doc_id} fallback={<Show when={c.title}><b>{c.title}</b></Show>}>
                    <button class="doc-link" data-testid={`contrib-doc-${c.doc_id}`} onClick={() => openLabDoc(c.doc_id!)}>{c.title}</button>
                  </Show>
                  <Show when={c.detail && c.detail !== c.title}><div classList={{ dim: !!c.title }}>{c.detail}</div></Show>
                </div>
              )}
            </For>
          </div>
        </section>
      </div>
    </section>
  );
}

/** The skill file's markdown: headings, bullets and paragraphs (inline bold/code via Md). */
export function SkillDoc(props: { text: string }) {
  const blocks = () => props.text.split("\n").filter((l) => l.trim() !== "");
  return (
    <For each={blocks()}>
      {(l) =>
        l.startsWith("## ") ? <h4>{l.slice(3)}</h4>
        : l.startsWith("# ") ? <h4 class="skill-title">{l.slice(2)}</h4>
        : /^\s*[-*] /.test(l) ? <div class="li"><Md text={l.replace(/^\s*[-*] /, "")} /></div>
        : <p><Md text={l} /></p>
      }
    </For>
  );
}
