import { Show, onCleanup, onMount } from "solid-js";
import { themeKey } from "../lib/settings";
import { createHive, type HiveAgent } from "./scene";

/** The crew as 8-bit animals. Pure view: the caller maps backend agents to `HiveAgent`. */
/** Rebuilt when the theme changes, so the pixel world picks up the new palette. */
type Props = { crew: () => HiveAgent[]; terminal: () => string[]; onAgentClick?: (id: string) => void; onOrder?: (ids: string[], station: string) => void };
export function HiveView(props: Props) {
  return <Show when={themeKey()} keyed>{(_key: string) => <HiveInner {...props} />}</Show>;
}

function HiveInner(props: Props) {
  let host!: HTMLDivElement;
  let dispose: (() => void) | undefined;
  let cancelled = false;

  onMount(async () => {
    const d = await createHive(host, {
      crew: props.crew,
      title: () => "BEEFMASTER CREW",
      terminalLines: props.terminal,
      onAgentClick: (id) => props.onAgentClick?.(id),
      onOrder: (ids, station) => props.onOrder?.(ids, station),
    });
    if (cancelled) d();
    else dispose = d;
  });
  onCleanup(() => {
    cancelled = true;
    dispose?.();
  });

  return <div class="hive" ref={host} data-testid="hive" />;
}
