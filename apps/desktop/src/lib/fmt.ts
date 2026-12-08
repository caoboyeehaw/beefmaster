export const usd = (n: number | null | undefined, d = 2) =>
  n == null || !Number.isFinite(n) ? "—" : n.toLocaleString("en-US", { style: "currency", currency: "USD", minimumFractionDigits: d, maximumFractionDigits: d });
export const num = (n: number | null | undefined, d = 2) =>
  n == null || !Number.isFinite(n) ? "—" : n.toLocaleString("en-US", { minimumFractionDigits: d, maximumFractionDigits: d });
export const pct = (n: number | null | undefined, d = 2) => (n == null || !Number.isFinite(n) ? "—" : `${(n * 100).toFixed(d)}%`);
export const signed = (n: number, f: (x: number) => string = usd) => (n > 0 ? "+" : "") + f(n);
export const pnlClass = (n: number) => (n > 0 ? "up" : n < 0 ? "down" : "");
export const compact = (n: number) => (Math.abs(n) >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : Math.abs(n) >= 1e3 ? `${(n / 1e3).toFixed(1)}K` : String(Math.round(n)));
export const dateStr = (sec: number) => new Date(sec * 1000).toISOString().slice(0, 10);
export const timeStr = (ms: number) => new Date(ms).toLocaleTimeString("en-US", { hour12: false });
export const dayTs = (iso: string) => Math.floor(new Date(`${iso}T00:00:00Z`).getTime() / 1000);
export const dte = (expirySec: number) => Math.max(0, (expirySec * 1000 - Date.now()) / 86400000);
export const instLabel = (i: { kind: string; symbol: string; right?: string; strike?: number; expiry?: number }) =>
  i.kind === "option" ? `${(i as { underlying?: string }).underlying ?? i.symbol} ${dateStr(i.expiry!)} ${i.strike} ${i.right === "call" ? "C" : "P"}` : i.symbol;
