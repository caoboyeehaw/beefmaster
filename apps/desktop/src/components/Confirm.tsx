// "Are you sure?" over a blurred backdrop. `ask(...)` resolves true on confirm; `choose(...)`
// adds a second choice and resolves "ok", "alt" or null (cancel). App renders <ConfirmHost /> once.
import { Show, createSignal, onCleanup, onMount } from "solid-js";

type Answer = "ok" | "alt" | null;
interface Ask { title: string; body: string; confirm: string; alt?: string; resolve: (a: Answer) => void }
const [pending, setPending] = createSignal<Ask | null>(null);

export function ask(title: string, body: string, confirm = "Delete"): Promise<boolean> {
  return choose(title, body, confirm).then((a) => a === "ok");
}

/** Like `ask`, with a second, safe choice (`alt`) beside the confirm button. */
export function choose(title: string, body: string, confirm: string, alt?: string): Promise<Answer> {
  pending()?.resolve(null);
  return new Promise((resolve) => setPending({ title, body, confirm, alt, resolve }));
}

export function ConfirmHost() {
  const done = (a: Answer) => { const p = pending(); setPending(null); p?.resolve(a); };
  return (
    <Show when={pending()}>
      {(p) => {
        onMount(() => {
          const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") done(null); if (e.key === "Enter") done("ok"); };
          window.addEventListener("keydown", onKey);
          onCleanup(() => window.removeEventListener("keydown", onKey));
        });
        return (
          <div class="chat-modal-bg confirm-bg" data-testid="confirm-modal" onMouseDown={(e) => { if (e.target === e.currentTarget) done(null); }}>
            <div class="confirm" role="alertdialog" aria-label={p().title}>
              <b>{p().title}</b>
              <p>{p().body}</p>
              <div class="confirm-btns">
                <button class="btn" data-testid="confirm-cancel" onClick={() => done(null)}>Cancel</button>
                <Show when={p().alt}><button class="btn" data-testid="confirm-alt" onClick={() => done("alt")}>{p().alt}</button></Show>
                <button class="btn danger" data-testid="confirm-ok" ref={(el) => queueMicrotask(() => el.focus())} onClick={() => done("ok")}>{p().confirm}</button>
              </div>
            </div>
          </div>
        );
      }}
    </Show>
  );
}
