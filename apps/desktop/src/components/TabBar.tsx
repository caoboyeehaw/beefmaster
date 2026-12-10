// The top tab bar, with an icon per tab (Settings > Appearance > Tab icons).
// Icons: Lucide (lucide-static 1.89.0, ISC). Only the icons used here are vendored, copied
// verbatim from the package's icons/*.svg; source, version and license in src/assets/ICONS.md.
// Strokes use currentColor, so the icon follows the tab's text color in both themes.
import { For, Show, createEffect, onCleanup, onMount } from "solid-js";
import { settings } from "../lib/settings";
import { TABS, TAB_TIPS, type Tab, setTab, tab } from "../lib/store";

const ICONS: Record<Tab, string> = {
  // newspaper
  News: '<path d="M15 18h-5"/><path d="M18 14h-8"/><path d="M4 22h16a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2H8a2 2 0 0 0-2 2v16a2 2 0 0 1-4 0v-9a2 2 0 0 1 2-2h2"/><rect width="8" height="4" x="10" y="6" rx="1"/>',
  // activity
  Monitor: '<path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2"/>',
  // arrow-right-left
  Trade: '<path d="m16 3 4 4-4 4"/><path d="M20 7H4"/><path d="m8 21-4-4 4-4"/><path d="M4 17h16"/>',
  // chart-spline (a risk-profile curve)
  Analyze: '<path d="M3 3v16a2 2 0 0 0 2 2h16"/><path d="M7 16c.5-2 1.5-7 4-7 2 0 2 3 4 3 2.5 0 4.5-5 5-7"/>',
  // eye
  Watchlist: '<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><circle cx="12" cy="12" r="3"/>',
  // chart-candlestick
  Charts: '<path d="M9 5v4"/><rect width="4" height="6" x="7" y="9" rx="1"/><path d="M9 15v2"/><path d="M17 3v2"/><rect width="4" height="8" x="15" y="5" rx="1"/><path d="M17 13v3"/><path d="M3 3v16a2 2 0 0 0 2 2h16"/>',
  // history
  Backtest: '<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/>',
  // book-search
  Research: '<path d="M11 22H5.5a1 1 0 0 1 0-5h4.501"/><path d="m21 22-1.879-1.878"/><path d="M3 19.5v-15A2.5 2.5 0 0 1 5.5 2H18a1 1 0 0 1 1 1v8"/><circle cx="17" cy="18" r="3"/>',
  // workflow (two nodes and an edge)
  Blend: '<rect width="8" height="8" x="3" y="3" rx="2"/><path d="M7 11v4a2 2 0 0 0 2 2h4"/><rect width="8" height="8" x="13" y="13" rx="2"/>',
  // bot
  Agents: '<path d="M12 8V4H8"/><rect width="16" height="12" x="4" y="8" rx="2"/><path d="M2 14h2"/><path d="M20 14h2"/><path d="M15 13v2"/><path d="M9 13v2"/>',
  // flask-conical
  Lab: '<path d="M14 2v6a2 2 0 0 0 .245.96l5.51 10.08A2 2 0 0 1 18 22H6a2 2 0 0 1-1.755-2.96l5.51-10.08A2 2 0 0 0 10 8V2"/><path d="M6.453 15h11.094"/><path d="M8.5 2h7"/>',
  // id-card
  Profiles: '<path d="M13 19a4 4 0 0 0-8 0"/><path d="M16 10h2"/><path d="M16 14h2"/><circle cx="9" cy="12" r="3"/><rect x="2" y="5" width="20" height="14" rx="2"/>',
  // graduation-cap
  Education: '<path d="M21.42 10.922a1 1 0 0 0-.019-1.838L12.83 5.18a2 2 0 0 0-1.66 0L2.6 9.08a1 1 0 0 0 0 1.832l8.57 3.908a2 2 0 0 0 1.66 0z"/><path d="M22 10v6"/><path d="M6 12.5V16a6 3 0 0 0 12 0v-3.5"/>',
  // network
  System: '<rect x="16" y="16" width="6" height="6" rx="1"/><rect x="2" y="16" width="6" height="6" rx="1"/><rect x="9" y="2" width="6" height="6" rx="1"/><path d="M5 16v-3a1 1 0 0 1 1-1h12a1 1 0 0 1 1 1v3"/><path d="M12 12V8"/>',
  // code-xml
  Code: '<path d="m18 16 4-4-4-4"/><path d="m6 8-4 4 4 4"/><path d="m14.5 4-5 16"/>',
};

/** The tab's icon, sized and colored by CSS (`.tab-icon`). Decorative: the tab's label or tooltip names it. */
export function TabIcon(props: { tab: Tab }) {
  return <svg class="tab-icon" viewBox="0 0 24 24" aria-hidden="true" innerHTML={ICONS[props.tab]} />;
}

/** When icons and labels do not fit the window, inactive tabs show only their icon ("compact"). */
export function TabBar() {
  let nav!: HTMLElement;
  const fit = () => {
    nav.classList.remove("compact");
    nav.classList.toggle("compact", settings().tabIcons === "both" && nav.scrollWidth > nav.clientWidth);
  };
  onMount(() => {
    const ro = new ResizeObserver(fit);
    ro.observe(nav);
    void document.fonts?.ready.then(fit);
    onCleanup(() => ro.disconnect());
  });
  // Font, text size, icon mode and the active tab (its label always shows) change the width.
  createEffect(() => {
    const s = settings();
    void [s.font, s.textSize, s.tabIcons, tab()];
    queueMicrotask(fit);
  });
  const tip = (t: Tab) => (settings().tabIcons === "labels" ? TAB_TIPS[t] : `${t}: ${TAB_TIPS[t]}`);
  return (
    <nav class="tabs" ref={nav} data-testid="tabs">
      <For each={TABS}>
        {(t) => (
          <button class="tab" classList={{ active: tab() === t }} data-testid={`tab-${t.toLowerCase()}`} aria-label={t} data-tip={tip(t)} onClick={() => setTab(t)}>
            <Show when={settings().tabIcons !== "labels"}><TabIcon tab={t} /></Show>
            <Show when={settings().tabIcons !== "icons"}><span class="tab-label">{t}</span></Show>
          </button>
        )}
      </For>
    </nav>
  );
}
