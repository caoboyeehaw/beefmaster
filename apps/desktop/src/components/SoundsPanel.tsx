// System > Sounds: every named UI sound, default or the user's own MP3, and the folder to drop
// replacements into (same file name). Levels live in Settings > Sound.
import { For, Show, createSignal, onMount } from "solid-js";
import { call } from "../lib/backend";
import type { SoundsInfo } from "../lib/bindings/SoundsInfo";
import { settings } from "../lib/settings";
import { SOUND_LABELS, type SoundName, play, reloadSounds } from "../lib/sound";

export function SoundsPanel() {
  const [info, setInfo] = createSignal<SoundsInfo | null>(null);
  const [msg, setMsg] = createSignal("");
  const apply = async (p: Promise<SoundsInfo>, done = "") => {
    try {
      const i = await p;
      setInfo(i);
      await reloadSounds(i);
      setMsg(done);
    } catch (e) {
      setMsg(e instanceof Error ? e.message : String(e));
    }
  };
  const rescan = () => apply(call<SoundsInfo>("sounds"), "Rescanned the folder.");
  onMount(() => void apply(call<SoundsInfo>("sounds")));
  const open = async () => {
    try { await call("sounds_open_folder"); setMsg(""); } catch (e) { setMsg(e instanceof Error ? e.message : String(e)); }
  };
  const custom = () => info()?.sounds.filter((s) => s.custom).length ?? 0;

  return (
    <section class="pane sounds" data-testid="sounds-panel">
      <h3>
        Sounds
        <span class="dim"> {info() ? `${custom()} custom of ${info()!.sounds.length}` : ""}{settings().soundMute ? " · muted in Settings" : ""}</span>
        <span class="grow" />
        <button class="btn" data-testid="sounds-rescan" onClick={() => void rescan()}>Rescan</button>
      </h3>
      <Show when={info()}>
        {(i) => (
          <>
            <div class="sounds-path">
              <span class="dim">Drop an MP3 with the same file name into</span>
              <code data-testid="sounds-dir">{i().dir}</code>
              <button class="btn mini" data-testid="sounds-open" onClick={() => void open()}>Open folder</button>
              <span class="dim">then Rescan. Up to {i().max_bytes / 1048576} MB each.</span>
            </div>
            <table class="grid" data-testid="sounds-table">
              <thead><tr><th>Sound</th><th>When</th><th>File name</th><th>Using</th><th /></tr></thead>
              <tbody>
                <For each={i().sounds}>
                  {(s) => (
                    <tr data-testid={`sound-${s.name}`}>
                      <td>{s.name}</td>
                      <td class="dim">{SOUND_LABELS[s.name as SoundName] ?? ""}</td>
                      <td><code>{s.file}</code></td>
                      <td>
                        <Show when={s.custom} fallback={<span class="dim">default</span>}>
                          <span class="custom" title={s.path}>your MP3 ({Math.max(1, Math.round((s.bytes ?? 0) / 1024))} KB)</span>
                        </Show>
                        <Show when={s.problem}><span class="problem"> · ignored: {s.problem}</span></Show>
                      </td>
                      <td>
                        <button class="btn mini" data-testid={`sound-play-${s.name}`} onClick={() => play(s.name as SoundName)}>Play</button>
                        <button class="btn mini" data-testid={`sound-reset-${s.name}`} disabled={!s.custom && !s.problem}
                          title="Back to the default. Your file is kept as .mp3.bak."
                          onClick={() => void apply(call<SoundsInfo>("sound_reset", { name: s.name }), `${s.file}: back to the default (yours kept as ${s.file}.bak).`)}>Reset</button>
                      </td>
                    </tr>
                  )}
                </For>
              </tbody>
            </table>
          </>
        )}
      </Show>
      <Show when={msg()}><p class="dim small" data-testid="sounds-msg">{msg()}</p></Show>
      <p class="dim small" data-testid="sounds-credits">
        Default sounds: "Interface Sounds" by Kenney (kenney.nl/assets/interface-sounds), CC0 public domain. Per-file credits in <code>sounds/CREDITS.md</code>.
      </p>
    </section>
  );
}
