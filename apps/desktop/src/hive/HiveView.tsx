import { onCleanup, onMount } from "solid-js";
import { createHive, type HiveAgent } from "./scene";

/** The five Clawds. Pure view: the caller maps backend agents to `HiveAgent`. */
export function HiveView(props: { crew: () => HiveAgent[]; terminal: () => string[]; onAgentClick?: (id: string) => void }) {
  let host!: HTMLDivElement;
  let dispose: (() => void) | undefined;
  let cancelled = false;

  onMount(async () => {
    const d = await createHive(host, {
      crew: props.crew,
      title: () => "BEEFMASTER CREW",
      terminalLines: props.terminal,
      onAgentClick: (id) => props.onAgentClick?.(id),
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
