import { createSignal, onCleanup, onMount, type Accessor } from "solid-js";

/** Run `fn` now and every `ms`; exposes the last result and error. */
export function createPoll<T>(fn: () => Promise<T>, ms: number): { data: Accessor<T | undefined>; error: Accessor<string>; reload: () => Promise<void> } {
  const [data, setData] = createSignal<T>();
  const [error, setError] = createSignal("");
  const reload = async () => {
    try {
      const v = await fn();
      setData(() => v);
      setError("");
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };
  let t: number | undefined;
  onMount(() => {
    void reload();
    t = window.setInterval(() => void reload(), ms);
  });
  onCleanup(() => window.clearInterval(t));
  return { data, error, reload };
}
