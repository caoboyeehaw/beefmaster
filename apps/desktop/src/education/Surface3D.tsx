// Option visualizer: a strategy's P&L, value or one Greek over underlying price x days to expiry,
// as a rotatable 3D surface or in 2D (SurfaceView.tsx draws both).
import { For, Show, createResource, createSignal } from "solid-js";
import { STRATEGIES, fetchSurface, reorderStrikes, type Metric } from "./api";
import { Offline, Slider } from "./charts";
import { METRICS, SPOT, Surface2D, SurfaceCanvas, ViewSwitch, fmtVal, grid3d, type View } from "./SurfaceView";

export function Surface3D() {
  const [sid, setSid] = createSignal("condor");
  const [metric, setMetric] = createSignal<Metric>("pnl");
  const def = () => STRATEGIES.find((s) => s.id === sid())!;
  const [st, setSt] = createSignal<{ id: string; v: number[] }>({ id: "", v: [] });
  const ks = () => (st().id === sid() ? st().v : def().strikes.map((s) => Math.round(s.rel * SPOT)));
  const [vol, setVol] = createSignal(25);
  const [rate, setRate] = createSignal(4);
  const [days, setDays] = createSignal(60);
  const [mode, setMode] = createSignal<View>("3d");
  const [res] = createResource(() => grid3d(true, def().legs(ks(), SPOT), vol() / 100, metric(), days(), rate() / 100), fetchSurface);

  const setK = (i: number, v: number) => setSt({ id: sid(), v: reorderStrikes(ks(), i, v) });
  const perContract = () => metric() === "value" || metric() === "pnl";

  return (
    <div class="edu-demo s3d" data-testid="surface3d">
      <div class="s3d-main">
        <Show when={mode() === "3d"}><SurfaceCanvas sf={res.latest} strikes={ks()} loading={res.loading} /></Show>
        <Show when={mode() === "2d"}>
          <Show when={res.latest}>{(sf) => <Surface2D sf={sf()} strikes={ks()} perContract={perContract()} />}</Show>
        </Show>
        <Show when={res.error}><Offline err={res.error} /></Show>
      </div>
      <div class="s3d-ctl edu-ctl">
        <label class="edu-slider"><span class="sl-l">View</span>
          <ViewSwitch value={mode()} onChange={setMode} testid="s3d-mode" /></label>
        <label class="edu-slider"><span class="sl-l">Strategy</span>
          <select value={sid()} data-testid="s3d-strategy" onChange={(e) => setSid(e.currentTarget.value)}>
            <For each={STRATEGIES}>{(s) => <option value={s.id} selected={s.id === sid()}>{s.name}</option>}</For>
          </select></label>
        <label class="edu-slider"><span class="sl-l">Show</span>
          <select value={metric()} data-testid="s3d-metric" onChange={(e) => setMetric(e.currentTarget.value as Metric)}>
            <For each={METRICS}>{(m) => <option value={m.id} selected={m.id === metric()}>{m.label}</option>}</For>
          </select></label>
        <For each={def().strikes}>{(s, i) => <Slider label={s.label} value={ks()[i()]} min={70} max={130} onInput={(v) => setK(i(), v)} fmt={(v) => `$${v}`} testid={`s3d-k${i()}`} />}</For>
        <Slider label="Volatility" value={vol()} min={5} max={120} onInput={setVol} fmt={(v) => `${v}%`} testid="s3d-vol" />
        <Slider label="Interest rate" value={rate()} min={0} max={10} step={0.25} onInput={setRate} fmt={(v) => `${v.toFixed(2)}%`} testid="s3d-rate" />
        <Slider label="Longest expiry" value={days()} min={7} max={180} onInput={setDays} fmt={(v) => `${v} days`} testid="s3d-days" />
        <Show when={res.latest}>
          {(sf) => (
            <dl class="edu-read">
              <div><dt>Cost to open (at $100, {days()} days)</dt><dd>{sf().entry >= 0 ? "pay" : "receive"} ${Math.abs(sf().entry * 100).toFixed(2)} per contract</dd></div>
              <div><dt>Surface range</dt><dd>{fmtVal(sf().metric, sf().min)} to {fmtVal(sf().metric, sf().max)}</dd></div>
            </dl>
          )}
        </Show>
        <p class="dim small">Prices are Black-Scholes-Merton (European, no dividends) from bm-options, per share; one contract is 100 shares. Theta is per calendar day, vega per volatility point, rho per 1% rate.</p>
      </div>
    </div>
  );
}

