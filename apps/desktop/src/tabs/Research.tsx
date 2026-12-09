import { For, Show, onMount } from "solid-js";
import { catalog, catalogError, loadCatalog, setBacktestSeed, setTab, viewCode } from "../lib/store";

export function Research() {
  onMount(() => void loadCatalog());
  return (
    <div class="tab research" data-testid="view-research">
      <Show when={catalogError()}><div class="err">{catalogError()}</div></Show>
      
      <div class="cards" data-testid="catalog-cards">
        <For each={catalog()}>
          {(s) => (
            <article class="card" data-testid={`card-${s.id}`}>
              <div class="card-h"><b>{s.name}</b><span class="badge">{s.category}</span></div>
              <div class="cite">{s.citation}</div>
              <p>{s.description}</p>
              <div class="dim">symbols: {s.required_symbols.join(", ")}{s.params.length ? ` · params: ${s.params.map((p) => `${p.label} ${p.default}`).join(", ")}` : ""}</div>
              <Show when={s.synthetic_options}><div class="note">uses synthetic option prices</div></Show>
              <button class="btn" data-testid={`backtest-this-${s.id}`} onClick={() => { setBacktestSeed(s.id); setTab("Backtest"); }}>Backtest this</button>
              <button class="btn" data-testid={`code-${s.id}`} onClick={() => viewCode(s.id)}>View code</button>
            </article>
          )}
        </For>
      </div>
    </div>
  );
}
