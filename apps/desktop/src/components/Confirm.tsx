// "Are you sure?" over a blurred backdrop. `ask(...)` resolves true on confirm; App renders
// <ConfirmHost /> once.
import { Show, createSignal, onCleanup, onMount } from "solid-js";

interface Ask { title: string; body: string; confirm: string; resolve: (ok: boolean) => void }
const [pending, setPending] = createSignal<Ask | null>(null);

export function ask(title: string, body: string, confirm = "Delete"): Promise<boolean> {
  pending()?.resolve(false);
  return new Promise((resolve) => setPending({ title, body, confirm, resolve }));
}

export function ConfirmHost() {
  const done = (ok: boolean) => { const p = pending(); setPending(null); p?.resolve(ok); };
  return (
    <Show when={pending()}>
      {(p) => {
        onMount(() => {
          const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") done(false); if (e.key === "Enter") done(true); };
          window.addEventListener("keydown", onKey);
          onCleanup(() => window.removeEventListener("keydown", onKey));
        });
        return (
          <div class="chat-modal-bg confirm-bg" data-testid="confirm-modal" onMouseDown={(e) => { if (e.target === e.currentTarget) done(false); }}>
            <div class="confirm" role="alertdialog" aria-label={p().title}>
              <b>{p().title}</b>
              <p>{p().body}</p>
              <div class="confirm-btns">
                <button class="btn" data-testid="confirm-cancel" onClick={() => done(false)}>Cancel</button>
                <button class="btn danger" data-testid="confirm-ok" ref={(el) => queueMicrotask(() => el.focus())} onClick={() => done(true)}>{p().confirm}</button>
              </div>
            </div>
          </div>
        );
      }}
    </Show>
  );
}
