import { For, Show, createSignal } from "solid-js";
import { CONCEPTS, byId, type Group } from "../education/content";
import { Seg } from "../education/charts";
import "../education/education.css";

// Module-level so the open page survives switching to another tab and back.
const [page, setPage] = createSignal<string | null>(null);
const [group, setGroup] = createSignal<Group | "All">("All");

const open = (id: string | null) => {
  setPage(id);
  document.querySelector(".main")?.scrollTo(0, 0);
};

function Home() {
  const groups: (Group | "All")[] = ["All", "Markets", "Options", "Risk", "Testing", "Strategy", "Visual"];
  const shown = () => CONCEPTS.filter((c) => group() === "All" || c.group === group());
  return (
    <div class="edu" data-testid="edu-home">
      <div class="edu-head">
        <div>
          <h2>Education</h2>
          <p class="dim">Short lessons on every part of the market Beefmaster touches, each with a diagram you can play with. Paper money only: nothing here places an order.</p>
        </div>
        <Seg value={group()} onChange={setGroup} options={groups.map((g) => ({ id: g, label: g }))} testid="edu-filter" />
      </div>
      <div class="cards edu-cards" data-testid="edu-cards">
        <For each={shown()}>
          {(c) => (
            <article class="card" classList={{ visual: c.group === "Visual" }} data-testid={`edu-card-${c.id}`}>
              <div class="card-h"><b>{c.title}</b><span class="badge">{c.group}</span></div>
              <p>{c.summary}</p>
              <button class="btn" data-testid={`edu-expand-${c.id}`} onClick={() => open(c.id)}>Expand</button>
            </article>
          )}
        </For>
      </div>
    </div>
  );
}

function Page(props: { id: string }) {
  const c = () => byId(props.id)!;
  const idx = () => CONCEPTS.findIndex((x) => x.id === props.id);
  const prev = () => CONCEPTS[idx() - 1];
  const next = () => CONCEPTS[idx() + 1];
  return (
    <div class="edu page" data-testid={`edu-page-${props.id}`}>
      <div class="edu-bar">
        <button class="btn" data-testid="edu-back" onClick={() => open(null)}>← All lessons</button>
        <span class="badge">{c().group}</span>
        <h2>{c().title}</h2>
        <span class="grow" />
        <Show when={prev()}><button class="btn" onClick={() => open(prev()!.id)}>← {prev()!.title}</button></Show>
        <Show when={next()}><button class="btn" data-testid="edu-next" onClick={() => open(next()!.id)}>{next()!.title} →</button></Show>
      </div>
      <div class="edu-intro">
        <div class="edu-text">
          <p class="lead">{c().summary}</p>
          <For each={c().body}>{(p) => <p>{p}</p>}</For>
        </div>
        <aside class="pane edu-points">
          <h3>Key points</h3>
          <ul><For each={c().points}>{(p) => <li>{p}</li>}</For></ul>
          <Show when={c().inApp}><h3>In Beefmaster</h3><p class="small">{c().inApp}</p></Show>
        </aside>
      </div>
      <For each={c().demos}>
        {(d) => (
          <section class="pane edu-pane" data-testid="edu-demo">
            <h3>{d.title}</h3>
            <d.Comp />
          </section>
        )}
      </For>
      <p class="dim small">Educational illustration, not investment advice. Diagrams use made-up or model-priced numbers, not live market data.</p>
    </div>
  );
}

export function Education() {
  return (
    <div class="tab edu-tab" data-testid="view-education">
      <Show when={page()} fallback={<Home />}>{(id) => <Page id={id()} />}</Show>
    </div>
  );
}
