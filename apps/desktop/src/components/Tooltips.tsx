// Hover explanations: a small bubble for any element with `data-tip` (or a native `title`,
// which is moved to `data-tip` so the browser's own tooltip does not also show). Mounted once.
import { Show, createSignal, onCleanup, onMount } from "solid-js";

interface Tip { text: string; x: number; y: number; up: boolean; ax: number }

export function Tooltips() {
  const [tip, setTip] = createSignal<Tip | null>(null);
  onMount(() => {
    let timer: number | undefined;
    let current: Element | null = null;
    const hide = () => { window.clearTimeout(timer); current = null; setTip(null); };
    const target = (e: Event): HTMLElement | null => {
      const el = (e.target as Element | null)?.closest?.("[data-tip], [title]") as HTMLElement | null;
      if (!el) return null;
      const t = el.getAttribute("title");
      if (t) { el.dataset.tip = t; el.removeAttribute("title"); }
      return el.dataset.tip ? el : null;
    };
    const over = (e: MouseEvent) => {
      const el = target(e);
      if (el === current) return;
      hide();
      if (!el) return;
      current = el;
      timer = window.setTimeout(() => {
        if (current !== el || !el.isConnected) return;
        const r = el.getBoundingClientRect();
        const w = Math.min(300, window.innerWidth - 16);
        const x = Math.max(8, Math.min(r.left + r.width / 2 - 24, window.innerWidth - w - 8));
        const up = r.bottom + 60 > window.innerHeight;
        const ax = Math.max(6, Math.min(r.left + r.width / 2 - x - 4, w - 14));
        setTip({ text: el.dataset.tip ?? "", x, y: up ? r.top - 8 : r.bottom + 8, up, ax });
      }, 350);
    };
    document.addEventListener("mouseover", over);
    document.addEventListener("mousedown", hide, true);
    window.addEventListener("scroll", hide, true);
    window.addEventListener("blur", hide);
    onCleanup(() => {
      document.removeEventListener("mouseover", over);
      document.removeEventListener("mousedown", hide, true);
      window.removeEventListener("scroll", hide, true);
      window.removeEventListener("blur", hide);
    });
  });
  return (
    <Show when={tip()}>
      {(t) => (
        <div
          class="tipbubble"
          classList={{ up: t().up }}
          data-testid="tip-bubble"
          style={{ left: `${t().x}px`, top: `${t().y}px`, transform: t().up ? "translateY(-100%)" : "none", "--ax": `${t().ax}px` }}
        >
          {t().text}
        </div>
      )}
    </Show>
  );
}
