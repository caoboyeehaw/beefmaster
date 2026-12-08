import { onCleanup, onMount } from "solid-js";
import { crew, openChat, project, reap, state } from "../lib/store";
import { createHive } from "./scene";

export function HiveView() {
  let host!: HTMLDivElement;
  let dispose: (() => void) | undefined;
  let cancelled = false;

  onMount(async () => {
    const d = await createHive(host, {
      crew,
      projectName: () => project()?.name ?? "",
      terminalLines: () => {
        const ids = new Set(crew().map((a) => a.id));
        const nick = new Map(crew().map((a) => [a.id, a.nickname]));
        return state.snap.chat.filter((c) => ids.has(c.agent_id)).slice(-6).map((c) => `${nick.get(c.agent_id)}: ${c.text}`);
      },
      onAgentClick: openChat,
      reap,
    });
    if (cancelled) d();
    else dispose = d;
  });
  onCleanup(() => {
    cancelled = true;
    dispose?.();
  });

  return <div class="hive" ref={host} />;
}
