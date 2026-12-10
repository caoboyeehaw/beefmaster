// User preferences: persisted in localStorage, applied to <html> as data attributes and CSS
// variables (styles.css owns the actual palettes and font stacks).
import { createEffect, createRoot, createSignal } from "solid-js";

export type Theme = "dark" | "light" | "system";
export type Accent = "coral" | "teal" | "blue" | "violet" | "gold";
export type UiFont = "vscode" | "alphazefa";
export type TextSize = "small" | "medium" | "large";
export type TabIcons = "both" | "icons" | "labels";
/** Mic buttons: click to start and stop, or hold while talking. */
export type SpeechMode = "toggle" | "hold";

export interface Settings {
  theme: Theme;
  accent: Accent;
  font: UiFont;
  textSize: TextSize;
  /** Top tab bar: icon and label, icon only (label in the tooltip), or label only. */
  tabIcons: TabIcons;
  /** Ask before a manual ticket is sent (agents never see this; the risk engine still applies). */
  confirmOrders: boolean;
  /** Account selected at startup. */
  defaultAccount: string;
  /** Tab shown at startup. */
  startTab: string;
  /** Header/account refresh, seconds. */
  refreshSecs: number;
  /** Show the helper in the bottom-right corner. */
  helper: boolean;
  /** News world map: importance heat map over the map (toggled from the map itself). */
  newsHeat: boolean;
  /** UI sounds (lib/sound.ts): all off when muted. */
  soundMute: boolean;
  /** Master volume, 0..1. */
  soundVolume: number;
  /** Levels per group, 0..1, multiplied by the master volume. */
  soundHover: number;
  soundUi: number;
  soundAlerts: number;
  /** Speech to text model id (bm-speech catalog). */
  speechModel: string;
  speechMode: SpeechMode;
}

export const DEFAULTS: Settings = {
  theme: "dark",
  accent: "coral",
  font: "vscode",
  textSize: "medium",
  tabIcons: "both",
  confirmOrders: true,
  defaultAccount: "ensemble",
  startTab: "Monitor",
  refreshSecs: 5,
  helper: true,
  newsHeat: true,
  soundMute: false,
  soundVolume: 0.35,
  soundHover: 0.4,
  soundUi: 0.8,
  soundAlerts: 0.9,
  speechModel: "parakeet-v2",
  speechMode: "toggle",
};

const KEY = "beefmaster.settings.v1";

function load(): Settings {
  try {
    const raw = localStorage.getItem(KEY);
    return raw ? { ...DEFAULTS, ...(JSON.parse(raw) as Partial<Settings>) } : { ...DEFAULTS };
  } catch {
    return { ...DEFAULTS };
  }
}

const [settings, setAll] = createSignal<Settings>(load());
export { settings };

export function setSetting<K extends keyof Settings>(key: K, value: Settings[K]) {
  setAll({ ...settings(), [key]: value });
}
export function resetSettings() {
  setAll({ ...DEFAULTS });
}

const darkQuery = typeof window !== "undefined" ? window.matchMedia("(prefers-color-scheme: dark)") : undefined;
const [systemDark, setSystemDark] = createSignal(darkQuery?.matches ?? true);
darkQuery?.addEventListener("change", (e) => setSystemDark(e.matches));

/** The palette actually shown ("system" resolved). */
export const resolvedTheme = () => {
  const t = settings().theme;
  return t === "system" ? (systemDark() ? "dark" : "light") : t;
};

/** Changes whenever anything that affects canvas colors or fonts changes (charts re-read CSS). */
export const themeKey = () => `${resolvedTheme()}|${settings().accent}|${settings().font}|${settings().textSize}`;

const SIZES: Record<TextSize, [number, number, number]> = { small: [12, 11, 10], medium: [13, 12, 11], large: [14, 13, 12] };

createRoot(() => {
  createEffect(() => {
    const s = settings();
    try { localStorage.setItem(KEY, JSON.stringify(s)); } catch { /* private mode: keep in memory */ }
    const root = document.documentElement;
    root.dataset.theme = resolvedTheme();
    root.dataset.accent = s.accent;
    root.dataset.font = s.font;
    const [fs, sm, xs] = SIZES[s.textSize];
    root.style.setProperty("--fs", `${fs}px`);
    root.style.setProperty("--fs-sm", `${sm}px`);
    root.style.setProperty("--fs-xs", `${xs}px`);
  });
});
