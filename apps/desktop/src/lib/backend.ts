// The only door to the Rust side. Tauri shell: invoke("call"). Plain browser (dev, Playwright):
// POST http://127.0.0.1:1421/api/<cmd> against bm-server. No mock data on either path.
import { createSignal } from "solid-js";

const SERVER = "http://127.0.0.1:1421";

export class BackendOffline extends Error {
  constructor(msg: string) {
    super(msg);
    this.name = "BackendOffline";
  }
}

export const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
export const backendKind = () => (inTauri() ? "tauri" : "http");

const [online, setOnline] = createSignal<boolean | null>(null);
export { online };

export async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  try {
    let out: T;
    if (inTauri()) {
      const { invoke } = await import("@tauri-apps/api/core");
      out = await invoke<T>("call", { cmd, args });
    } else {
      let res: Response;
      try {
        res = await fetch(`${SERVER}/api/${cmd}`, {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify(args),
        });
      } catch {
        throw new BackendOffline(`bm-server unreachable at ${SERVER}`);
      }
      const text = await res.text();
      let body: unknown = text;
      try { body = JSON.parse(text); } catch { /* keep text */ }
      // bm-server replies `{ "ok": value }` or `{ "error": message }`.
      const env = (typeof body === "object" && body !== null ? body : {}) as { ok?: T; error?: string };
      if (!res.ok || env.error !== undefined || !("ok" in env)) {
        const msg = env.error ?? (typeof body === "string" ? body : JSON.stringify(body));
        throw new Error(msg || `HTTP ${res.status}`);
      }
      out = env.ok as T;
    }
    setOnline(true);
    return out;
  } catch (e) {
    if (e instanceof BackendOffline) setOnline(false);
    throw e instanceof Error ? e : new Error(String(e));
  }
}
