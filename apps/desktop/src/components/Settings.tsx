// Settings: appearance, trading, data, about. Values live in lib/settings.ts (localStorage).
import { For, Show, createSignal, onCleanup, onMount, type JSX } from "solid-js";
import { backendKind, call } from "../lib/backend";
import type { HelperSettings } from "../lib/types";
import { HelperSprite } from "./Helper";
import { type Accent, DEFAULTS, type Settings as S, resetSettings, setSetting, settings } from "../lib/settings";
import { TABS, accounts } from "../lib/store";
import { SOUND_LABELS, SOUND_NAMES, type SoundName, play } from "../lib/sound";

const SECTIONS = ["Appearance", "Trading", "Data", "Sound", "Helper", "About"] as const;
type Section = (typeof SECTIONS)[number];

const ACCENTS: [Accent, string, string][] = [
  ["coral", "Coral", "#d97757"],
  ["teal", "Teal", "#3fa7a0"],
  ["blue", "Blue", "#4d8fe0"],
  ["violet", "Violet", "#9b7fe0"],
  ["gold", "Gold", "#d9a93f"],
];

function Seg<T extends string>(props: { value: T; options: [T, string][]; onChange: (v: T) => void; testid: string }) {
  return (
    <div class="seg" data-testid={props.testid}>
      <For each={props.options}>
        {([v, label]) => <button classList={{ on: props.value === v }} data-testid={`${props.testid}-${v}`} onClick={() => props.onChange(v)}>{label}</button>}
      </For>
    </div>
  );
}

function Row(props: { title: string; hint?: string; children: JSX.Element }) {
  return (
    <div class="set-row">
      <b>{props.title}</b>
      <Show when={props.hint}><p>{props.hint}</p></Show>
      <div>{props.children}</div>
    </div>
  );
}

export function Settings(props: { onClose: () => void }) {
  const [section, setSection] = createSignal<Section>("Appearance");
  const s = settings;
  const set = <K extends keyof S>(k: K) => (v: S[K]) => setSetting(k, v);

  onMount(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") props.onClose(); };
    window.addEventListener("keydown", onKey);
    onCleanup(() => window.removeEventListener("keydown", onKey));
  });

  return (
    <div class="modal-bg" onClick={(e) => e.target === e.currentTarget && props.onClose()}>
      <div class="settings" role="dialog" aria-label="Settings" data-testid="settings">
        <div class="settings-h">
          <span>Settings</span>
          <button class="icon-btn" title="Close (Esc)" data-testid="settings-close" onClick={() => props.onClose()}>
            <svg viewBox="0 0 14 14"><path d="M3 3l8 8M11 3l-8 8" /></svg>
          </button>
        </div>
        <nav>
          <For each={SECTIONS}>{(x) => <button classList={{ on: section() === x }} data-testid={`settings-${x.toLowerCase()}`} onClick={() => setSection(x)}>{x}</button>}</For>
        </nav>
        <section>
          <Show when={section() === "Appearance"}>
            <Row title="Theme" hint="System follows Windows light/dark mode.">
              <Seg testid="set-theme" value={s().theme} onChange={set("theme")} options={[["dark", "Dark"], ["light", "Light"], ["system", "System"]]} />
            </Row>
            <Row title="Accent color" hint="Buttons, focus and selection.">
              <div class="swatches" data-testid="set-accent">
                <For each={ACCENTS}>
                  {([id, label, hex]) => <button class="swatch" classList={{ on: s().accent === id }} title={label} data-testid={`set-accent-${id}`} style={{ background: hex }} onClick={() => setSetting("accent", id)} />}
                </For>
              </div>
            </Row>
            <Row title="Font" hint="VS Code's font stacks, or ALPHAZEFA (squared terminal mono).">
              <Seg testid="set-font" value={s().font} onChange={set("font")} options={[["vscode", "VS Code"], ["alphazefa", "ALPHAZEFA"]]} />
            </Row>
            <Row title="Text size">
              <Seg testid="set-size" value={s().textSize} onChange={set("textSize")} options={[["small", "Small"], ["medium", "Medium"], ["large", "Large"]]} />
            </Row>
            <Row title="Tab icons" hint="Icons only shows each tab's name in its tooltip.">
              <Seg testid="set-tab-icons" value={s().tabIcons} onChange={set("tabIcons")} options={[["both", "Icons + labels"], ["icons", "Icons only"], ["labels", "Labels only"]]} />
            </Row>
            <p class="font-sample">The quick brown fox: SPY 724.36 +0.45% · Δ 0.5215 Θ -1.93</p>
          </Show>
          <Show when={section() === "Trading"}>
            <Row title="Confirm manual orders" hint="Ask before a ticket is sent. The risk engine checks every order either way.">
              <input type="checkbox" data-testid="set-confirm" checked={s().confirmOrders} onChange={(e) => setSetting("confirmOrders", e.currentTarget.checked)} />
            </Row>
            <Row title="Default account" hint="Selected when the app starts.">
              <select data-testid="set-account" value={s().defaultAccount} onChange={(e) => setSetting("defaultAccount", e.currentTarget.value)}>
                <For each={accounts().length ? accounts().map((a) => a.id) : [s().defaultAccount]}>{(id) => <option value={id} selected={id === s().defaultAccount}>{id}</option>}</For>
              </select>
            </Row>
            <Row title="Start tab">
              <select data-testid="set-tab" value={s().startTab} onChange={(e) => setSetting("startTab", e.currentTarget.value)}>
                <For each={[...TABS]}>{(t) => <option value={t} selected={t === s().startTab}>{t}</option>}</For>
              </select>
            </Row>
          </Show>
          <Show when={section() === "Data"}>
            <Row title="Refresh interval" hint="Accounts, kill switch, scheduler and market quote.">
              <Seg testid="set-refresh" value={String(s().refreshSecs)} onChange={(v) => setSetting("refreshSecs", Number(v))} options={[["2", "2 s"], ["5", "5 s"], ["15", "15 s"], ["30", "30 s"]]} />
            </Row>
            <Row title="Market data" hint="Yahoo Finance, keyless, about 15 minutes delayed. Cached on disk.">
              <span class="dim small">Yahoo</span>
            </Row>
          </Show>
          <Show when={section() === "Sound"}>
            <SoundSection />
          </Show>
          <Show when={section() === "Helper"}>
            <HelperSection />
          </Show>
          <Show when={section() === "About"}>
            <Row title="Beefmaster" hint="Paper trading, backtesting and a five-Haiku research crew. Paper money only: there is no real-money order path.">
              <span class="dim small">v0.1.0</span>
            </Row>
            <Row title="Backend" hint={backendKind() === "tauri" ? "In-process (desktop app)." : "bm-server on 127.0.0.1:1421."}>
              <span class="dim small">{backendKind()}</span>
            </Row>
            <Row title="Fonts" hint="ALPHAZEFA: Source Code Pro and Noto Sans Mono derived, SIL Open Font License 1.1.">
              <span />
            </Row>
          </Show>
          <div class="row" style={{ "margin-top": "16px" }}>
            <button class="btn" data-testid="settings-reset" disabled={JSON.stringify(s()) === JSON.stringify(DEFAULTS)} onClick={resetSettings}>Reset to defaults</button>
          </div>
        </section>
      </div>
    </div>
  );
}

/** The helper's model, effort and (opt-in) code folder live in the backend (helper.json). */
function HelperSection() {
  const [h, setH] = createSignal<HelperSettings | null>(null);
  const [dir, setDir] = createSignal("");
  const [msg, setMsg] = createSignal("");
  onMount(() => call<HelperSettings>("helper_settings").then((x) => { setH(x); setDir(x.code_dir ?? ""); }, (e) => setMsg(String(e))));
  const save = async (patch: Partial<HelperSettings>) => {
    const cur = h();
    if (!cur) return;
    try {
      const x = await call<HelperSettings>("set_helper_settings", { settings: { ...cur, ...patch } });
      setH(x);
      setDir(x.code_dir ?? "");
      setMsg("Saved. New messages use these settings.");
    } catch (e) {
      setMsg(String(e));
    }
  };
  return (
    <>
      <Row title="Show the helper" hint="Claude, in the bottom-right corner. Click it to chat.">
        <span class="row"><HelperSprite size={32} /><input type="checkbox" data-testid="set-helper" checked={settings().helper} onChange={(e) => setSetting("helper", e.currentTarget.checked)} /></span>
      </Row>
      <Show when={h()}>
        {(x) => (
          <>
            <Row title="Model" hint="Runs through your own claude login. Default: Sonnet.">
              <Seg testid="set-helper-model" value={x().model} onChange={(v) => void save({ model: v })} options={[["haiku", "Haiku"], ["sonnet", "Sonnet"], ["opus", "Opus"]]} />
            </Row>
            <Row title="Effort" hint="Default: medium.">
              <Seg testid="set-helper-effort" value={x().effort} onChange={(v) => void save({ effort: v })} options={[["low", "Low"], ["medium", "Medium"], ["high", "High"], ["xhigh", "X-high"], ["max", "Max"]]} />
            </Row>
            <Row title="Visits agents" hint="Now and then, while the Agents tab is open, Claude walks over to an agent for a short chat (two exchanges on Haiku through your claude login). Read it in that agent's chat. You can also drop Claude onto an agent.">
              <input type="checkbox" data-testid="set-helper-visits" checked={x().visits} onChange={(e) => void save({ visits: e.currentTarget.checked })} />
            </Row>
            <Row title="Code folder" hint="Optional. The app's source folder: lets the helper read files and, only when you insist, edit them (no shell). Empty = no code access.">
              <span class="row">
                <input class="grow" data-testid="set-helper-dir" placeholder="C:\path\to\beefmaster" value={dir()} onInput={(e) => setDir(e.currentTarget.value)} />
                <button class="btn" data-testid="set-helper-dir-save" onClick={() => void save({ code_dir: dir().trim() || null })}>Save</button>
              </span>
            </Row>
          </>
        )}
      </Show>
      <Show when={msg()}><p class="dim small" data-testid="set-helper-msg">{msg()}</p></Show>
    </>
  );
}

/** UI sound levels (lib/sound.ts). Each level multiplies the master volume. */
function SoundSection() {
  const s = settings;
  const Level = (p: { title: string; hint: string; k: "soundVolume" | "soundHover" | "soundUi" | "soundAlerts"; sample: SoundName }) => (
    <Row title={p.title} hint={p.hint}>
      <span class="row vol">
        <input type="range" min={0} max={100} step={1} value={Math.round(s()[p.k] * 100)} data-testid={`set-${p.k}`}
          onInput={(e) => setSetting(p.k, Number(e.currentTarget.value) / 100)} onChange={() => play(p.sample)} />
        <span class="dim small">{Math.round(s()[p.k] * 100)}%</span>
      </span>
    </Row>
  );
  return (
    <>
      <Row title="Mute" hint="Silences every UI sound.">
        <input type="checkbox" data-testid="set-sound-mute" checked={s().soundMute} onChange={(e) => setSetting("soundMute", e.currentTarget.checked)} />
      </Row>
      <Level title="Master volume" hint="All sounds. Default 35%." k="soundVolume" sample="click" />
      <Level title="Hover" hint="The soft tick over buttons, tabs and cards." k="soundHover" sample="hover" />
      <Level title="Interface" hint="Clicks, tabs, toggles, popups." k="soundUi" sample="click" />
      <Level title="Alerts" hint="Order filled or rejected, saves, chat replies." k="soundAlerts" sample="notify" />
      <Row title="Preview" hint="Swap any of these for your own MP3 in System > Sounds.">
        <span class="sound-previews" data-testid="set-sound-previews">
          <For each={[...SOUND_NAMES]}>{(n) => <button class="btn mini" title={SOUND_LABELS[n]} data-testid={`set-sound-play-${n}`} onClick={() => play(n)}>{n}</button>}</For>
        </span>
      </Row>
      <Show when={s().soundMute}><p class="dim small">Muted: previews are silent too.</p></Show>
    </>
  );
}
