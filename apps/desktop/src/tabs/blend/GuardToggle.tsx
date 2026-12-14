// Crash-guard toggle of one ALLOCATE strategy. Shown only for catalog strategies whose
// parameter list has `guard` (bm-backtest `strategies/guard.rs`: 0 off, 1 market signals, 2 also
// a drawdown stop), read from the catalog, so no strategy id is written here. On sets `guard`
// to 1 in the sleeve's overrides; off removes the override (the default, 0). A level of 2 typed
// in the params field shows as "guard 2" and turns off like 1.
import { Show } from "solid-js";
import { catalog } from "../../lib/store";
import "./crash.css";

const TIP =
  "Crash guard (untested on real data): scales the strategy down or to cash when an equal-weight index of its symbols closes below its 200-day average, its 20-day volatility tops the 90th percentile of the past year, or the VIX is above 35 or above VIX3M. Off by default.";

/** Whether the catalog strategy `id` takes the `guard` parameter. */
export const takesGuard = (id: string) => !!catalog().find((c) => c.id === id)?.params.some((x) => x.key === "guard");

export function GuardToggle(p: { strategy: string; params: Record<string, number>; set: (params: Record<string, number>) => void; tid: string }) {
  const level = () => Math.round(p.params.guard ?? 0);
  const toggle = () => {
    const next = { ...p.params };
    if (level() > 0) delete next.guard;
    else next.guard = 1;
    p.set(next);
  };
  return (
    <Show when={takesGuard(p.strategy)}>
      <button class="gd-toggle" classList={{ on: level() > 0 }} aria-pressed={level() > 0} data-tip={TIP} data-testid={`${p.tid}-guard`} onClick={toggle}>
        {level() > 1 ? `guard ${level()}` : "guard"}
      </button>
    </Show>
  );
}
