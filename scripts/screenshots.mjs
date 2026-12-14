// Grounding screenshots + smoke checks for the UI.
//
//   cargo run -p bm-app --bin bm-server        # real backend on 127.0.0.1:1421
//   pnpm build && pnpm preview                 # serves http://localhost:1420
//   pnpm screenshots                           # writes docs/screenshots/<tab>.png
//
// First run on a new machine: `pnpm exec playwright install chromium`.
// Env: BASE_URL (default http://localhost:1420), OUT (default docs/screenshots),
//      ONLY (comma list of tabs to capture; "tabbar" = the tab bar close-ups),
//      SPEECH_WAV (WAV the fake microphone plays; default the bm-speech test clip), API_PORT (bm-server port when 1421 is taken), CHROMIUM_PATH (use an existing Chromium), RUN_CYCLE=1 (run one agent cycle first;
//      needs the `claude` CLI and spends tokens).
// Fails (exit 1) on page errors / console errors or when an expected element never appears.
import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { chromium } from "playwright";

const BASE = process.env.BASE_URL ?? "http://localhost:1420";
const OUT = process.env.OUT ?? "docs/screenshots";
mkdirSync(OUT, { recursive: true });

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH || undefined,
  args: [
    "--use-gl=swiftshader", "--enable-unsafe-swiftshader",
    // Speech to text: a fake microphone that plays a known clip, no permission prompt.
    "--use-fake-ui-for-media-stream", "--use-fake-device-for-media-stream",
    `--use-file-for-fake-audio-capture=${resolve(process.env.SPEECH_WAV ?? "crates/bm-speech/tests/data/jfk.wav")}`,
  ],
  ignoreDefaultArgs: ["--hide-scrollbars"], // show scrollbars as the desktop app does
});
const page = await browser.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 });
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
// API_PORT=1422: talk to a bm-server on another port (the UI always calls 1421, which the CSP allows).
if (process.env.API_PORT) {
  await page.route("http://127.0.0.1:1421/**", (r) => r.continue({ url: r.request().url().replace(":1421", `:${process.env.API_PORT}`) }));
}
let failed = false;
const fail = (msg) => {
  console.error("FAIL:", msg);
  failed = true;
};
const shot = (name) => page.screenshot({ path: `${OUT}/${name}.png` });
const T = (id) => `[data-testid="${id}"]`;
const must = async (sel, timeout = 20000, state = "visible") => {
  try {
    await page.waitForSelector(sel, { timeout, state });
    return true;
  } catch {
    fail(`timeout waiting for ${sel}`);
    return false;
  }
};

await page.goto(BASE);
if (await page.isVisible(T("backend-offline"))) fail("backend offline: start bm-server first");
await must(T("account-ensemble"));

const tabs = {
  news: async () => {
    await must(T("news-mic"));
    // Map (satellite style, borders), placed headlines, pop-ups from the feed, market news list.
    await must(T("world-map") + " canvas");
    await must(T("market-news-rows") + " .news-row", 30000);
    await must(T("map-popup"), 15000);
    await must(T("map-popup") + " " + T("severity"));
    // Importance heat map: on by default (legend shown, field painted); off is the plain map.
    await must(T("map-heat") + ".on");
    await must(T("map-heat-legend"));
    const heatPixels = () =>
      page.evaluate((sel) => {
        const c = document.querySelector(sel);
        if (!c || c.hidden) return 0;
        const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
        let n = 0;
        for (let i = 3; i < d.length; i += 4) if (d[i]) n++;
        return n;
      }, T("map-heat-layer"));
    await page.waitForFunction((sel) => {
      const c = document.querySelector(sel);
      return c && c.getContext("2d").getImageData(0, 0, c.width, c.height).data.some((v, i) => i % 4 === 3 && v);
    }, T("map-heat-layer"), { timeout: 10000 }).catch(() => fail("heat map: nothing painted"));
    await page.click(T("map-heat"));
    await must(T("map-heat-legend"), 5000, "detached");
    if (await heatPixels()) fail("heat map: still visible when off");
    await page.mouse.move(5, 500);
    await page.waitForTimeout(300);
    await shot("news-heat-off");
    await page.click(T("map-heat"));
    await must(T("map-heat-legend"));
    // Clicking a country (the US) lists its reports; a pop-up opens the full story.
    const box = await page.locator(T("world-map")).boundingBox();
    const k = Math.min(box.width / 360, box.height / 142);
    const x = box.x + (box.width - 360 * k) / 2 + 80 * k, y = box.y + (box.height - 142 * k) / 2 + 44 * k;
    await page.mouse.move(x, y);
    await page.mouse.click(x, y);
    await must(T("country-reports") + " .news-row");
    await shot("news-country");
    // Zoom in (button and wheel), then back to the whole world.
    await page.click(T("map-zoom-in"));
    await page.mouse.move(x, y);
    await page.mouse.wheel(0, -400);
    await must(T("world-map") + ".zoomed");
    await page.waitForTimeout(500);
    await shot("news-zoom");
    await page.click(T("map-world"));
    await page.waitForFunction((sel) => !document.querySelector(sel)?.classList.contains("zoomed"), T("world-map"));
    await page.click(T("map-popup"));
    await must(T("news-story"));
    // Hover explanation bubble.
    await page.hover(T("tab-research"));
    await must(T("tip-bubble"));
    await page.mouse.move(5, 500);
    // Feed scheduler popup from the top bar.
    await page.click(T("scheduler-status"));
    await must(T("scheduler-popup") + " .sched-row");
    const feeds = await page.locator(T("scheduler-popup") + " .sched-row").count();
    if (feeds < 9) fail(`scheduler: expected every feed listed, got ${feeds}`);
    await shot("scheduler");
    await page.keyboard.press("Escape");
    await page.waitForTimeout(400);
  },
  monitor: async () => {
    await must(T("accounts-grid") + " .pool");
    await must(T("journal-feed"));
    const before = await page.locator(T("accounts-grid") + " .pool").count();
    await page.click(T("pool-add"));
    await page.fill(T("pool-name"), "Screenshot pot");
    await page.fill(T("pool-cash"), "25000");
    await page.click(T("pool-create"));
    await page.waitForFunction(([sel, n]) => document.querySelectorAll(sel).length === n + 1, [T("accounts-grid") + " .pool", before]);
    const id = await page.locator(T("accounts-grid") + " .pool").last().getAttribute("data-testid");
    await page.click(T(id.replace("account-", "pool-del-")));
    await must(T("confirm-modal"));
    await page.waitForTimeout(300);
    await shot("pool-delete-confirm");
    await page.click(T("confirm-ok"));
    await page.waitForFunction(([sel, n]) => document.querySelectorAll(sel).length === n, [T("accounts-grid") + " .pool", before]);
    // Pool mix: give a blend and a strategy a share; the agents keep the rest.
    await page.click(T("pool-mix-agent-2"));
    await must(T("mix-editor"));
    await page.click(T("mix-add-blend"));
    await page.click(T("mix-add-strategy"));
    await must(T("mix-row-1"));
    const left = await page.locator(T("mix-agents-pct")).textContent();
    if (!left?.includes("60")) fail(`pool mix: expected agents 60%, got ${left}`);
    await page.waitForTimeout(300);
    await shot("pool-mix");
    await page.keyboard.press("Escape");
    await page.waitForTimeout(200);
    // Action limiter popup from the top bar.
    await page.click(T("limiter-status"));
    await must(T("limiter-popup") + " " + T("limit-order-pct"));
    await page.waitForTimeout(300);
    await shot("action-limiter");
    await page.keyboard.press("Escape");
    await page.waitForTimeout(300);
  },
  trade: async () => {
    await must(T("quote-box"));
    // Iron condor ticket with its risk graph.
    await page.click(T("mode-condor"));
    await must(T("ticket-legs") + " tbody tr td.r");
    // ~30 days out, short strikes ~5% OTM, 10-wide wings, 1 contract.
    const exps = await page.$$eval(T("expiry") + " option", (os) => os.map((o) => Number(o.value)));
    const exp = exps.find((e) => e > Date.now() / 1000 + 25 * 86400) ?? exps[exps.length - 1];
    await page.selectOption(T("expiry"), String(exp));
    await page.waitForTimeout(2000);
    await must(T("ticket-legs") + " tbody tr td.r");
    const atm = Number(await page.inputValue(T("strike-1")));
    const ks = await page.$$eval(T("strike-0") + " option", (os) => os.map((o) => Number(o.value)));
    const near = (x) => ks.reduce((a, b) => (Math.abs(b - x) < Math.abs(a - x) ? b : a));
    const legsK = [near(atm * 0.95 - 10), near(atm * 0.95), near(atm * 1.05), near(atm * 1.05 + 10)];
    for (const [i, k] of legsK.entries()) await page.selectOption(T(`strike-${i}`), String(k));
    await page.fill(T("qty"), "1");
    await page.waitForTimeout(2500); // let the dry-run risk check catch up
    await must(T("risk-chart-trade") + " polyline");
    await page.waitForTimeout(500);
    await shot("trade-iron-condor");
    // Short stock: the risk engine (bm-risk) rejects it before submit.
    await page.click(T("mode-stock"));
    await page.selectOption(T("side"), "sell");
    await page.fill(T("qty"), "50");
    await must(T("risk-check") + ".bad");
    await page.waitForTimeout(300);
    await shot("trade-risk-reject");
    await page.selectOption(T("side"), "buy");
    await page.fill(T("qty"), "1");
    await page.click(T("mode-vertical"));
    await must(T("ticket-legs") + " tbody tr td.r");
    await must(T("risk-chart-trade") + " polyline");
    await must(T("risk-check"));
  },
  analyze: async () => {
    await must(T("chain-grid") + " tbody tr td.clk");
    // ~30 days out; bull call spread: buy the ATM call, sell one ~5% higher.
    const exps = await page.$$eval(T("chain-expiry") + " option", (os) => os.map((o) => Number(o.value)));
    const exp = exps.find((e) => e > Date.now() / 1000 + 25 * 86400) ?? exps[exps.length - 1];
    await page.selectOption(T("chain-expiry"), String(exp));
    await page.waitForTimeout(2500);
    await must(T("chain-grid") + " tbody tr td.clk");
    await page.click(T("clear-legs"));
    const spot = Number((await page.textContent("span.dim >> text=spot")).split("spot ")[1].replace(/,/g, ""));
    const calls = page.locator(`${T("chain-grid")} td[data-testid^="ask-"][data-testid*="C"]`);
    const ids = await calls.evaluateAll((els) => els.map((e) => e.dataset.testid));
    const strikeOf = (id) => Number(id.slice(-8)) / 1000;
    const pick = (x) => ids.reduce((a, b) => (Math.abs(strikeOf(b) - x) < Math.abs(strikeOf(a) - x) ? b : a));
    const buy = pick(spot), sell = pick(spot * 1.05).replace("ask-", "bid-");
    await page.locator(T(buy)).scrollIntoViewIfNeeded();
    await page.click(T(buy));
    await page.click(T(sell));
    await page.locator(T(buy)).scrollIntoViewIfNeeded();
    await must(T("risk-chart") + " polyline");
    await must(T("risk-stats"));
    await page.click(T("calc-run"));
    await must(T("calc-out"));
    await page.locator(T("calculator")).screenshot({ path: `${OUT}/analyze-calculator.png` });
  },
  system: async () => {
    await must(T("connections-web"));
    await must(T("connections") + " .conn-item");
    // Sounds: every named sound with its drop-in file name and the folder.
    await must(T("sounds-table") + " " + T("sound-notify"));
    const rows = await page.locator(T("sounds-table") + " tbody tr").count();
    if (rows !== 9) fail(`system: expected 9 sounds, got ${rows}`);
    await page.locator(T("sounds-panel")).scrollIntoViewIfNeeded();
    await page.locator(T("sounds-panel")).screenshot({ path: `${OUT}/system-sounds.png` });
    await page.click(T("sound-play-success"));
    await page.locator(T("connections")).scrollIntoViewIfNeeded();
    await page.waitForTimeout(800);
  },
  blend: async () => {
    await must(T("blend-trend-guard"));
    await page.click(T("blend-dip-with-judgment"));
    await must(T("blend-traces") + " .bl-trace", 30000);
    await page.click(T("blend-backtest"));
    await must(T("blend-bt-result") + " " + T("blend-equity") + " polyline", 60000);
    if (await page.locator(T("blend-dirty")).count()) fail("blend: a freshly opened blend shows unsaved changes");
    // A new node on the root makes the draft dirty.
    await page.click(T("bl-add-root") + " button:nth-child(3)");
    await must(T("blend-dirty"));
    await page.waitForTimeout(400);
    await shot("blend-edit");
    await page.click(T("blend-trend-guard"));
    await must(T("blend-traces") + " .bl-trace", 30000);
    await page.waitForTimeout(400);
    // Zoo view, Generated section: all 1,064 generated rules, a rule's screen and its backtest.
    await page.click(T("blend-zoo-open"));
    await page.click(T("zoo-section-generated"));
    await must(T("gen-row-gen_0001"));
    const gsum = (await page.textContent(T("gen-summary"))) ?? "";
    if (!gsum.includes("1064 generated rules")) fail(`blend: generated summary: ${gsum}`);
    await page.click(T("gen-row-gen_0028"));
    await page.click(T("gen-run"));
    await must(`${T("gen-equity")} polyline, ${T("gen-run-error")}`, 60000);
    await page.waitForTimeout(300);
    await shot("blend-generated");
    await page.click(T("zoo-section-board"));
    await page.click(T("blend-zoo-open"));
    await must(T("blend-trend-guard"));
  },
  watchlist: async () => {
    await must(T("tile-AAPL"), 20000);
    const n = await page.locator(T("heatmap") + " .heat-tile").count();
    if (n < 50) fail(`watchlist: expected the market map, got ${n} tiles`);
    await must(T("sector-bars") + " .sector-bar");
    await must(T("watch-table") + " tbody tr");
    // Industries nest inside sectors; a tile's tooltip names its sector and industry.
    await must(T("heat-industry-Semiconductors"));
    await page.hover(T("tile-NVDA"));
    await must(".tipbubble");
    const tip = await page.textContent(".tipbubble");
    if (!tip.includes("Technology › Semiconductors")) fail(`watchlist: tile tooltip lacks sector › industry: ${tip}`);
    // Expanded sector bars: Technology opens to its industries.
    await page.click(T("sector-row-Technology"));
    await must(T("industry-row-Software"));
    await page.waitForTimeout(400);
    await shot("watchlist-sectors-open");
    // Zoom into a sector from its header, then an industry, then back out.
    await page.click(T("heat-sector-Technology"));
    await must(T("heat-crumbs"));
    if ((await page.locator(T("heatmap") + " .heat-sector").count()) !== 1) fail("watchlist: sector zoom should show one sector");
    await page.mouse.move(0, 0);
    await page.waitForTimeout(400);
    await shot("watchlist-zoom-sector");
    await page.click(T("heat-industry-Software"));
    await must(T("heat-industry-Software"));
    if ((await page.locator(T("heatmap") + " .heat-industry-h").count()) !== 1) fail("watchlist: industry zoom should show one industry");
    await page.mouse.move(0, 0);
    await page.waitForTimeout(400);
    await shot("watchlist-zoom-industry");
    await page.click(T("heat-all"));
    await page.waitForSelector(T("heat-crumbs"), { state: "detached" });
    // Every industry ranked flat.
    await page.click(T("sector-view-industries"));
    await must(T("industry-row-Banks"));
    await page.waitForTimeout(300);
    await shot("watchlist-industries");
    await page.click(T("sector-view-sectors"));
    await page.click(T("sector-row-Technology"));
    await page.waitForSelector(T("industry-row-Software"), { state: "detached" });
    await page.waitForTimeout(300);
  },
  charts: async () => {
    // Charts workstation: stats, indicators (Rust), drawing tools, chart types, compare, zoom, panes.
    await must(T("chart-canvas"));
    await must(T("stat-last"), 30000);
    await must(T("legend-sma"));
    await must(T("legend-volume"));
    await page.waitForTimeout(500);
    await shot("charts-default");
    // Every stat carries a hover explanation.
    const rows = await page.locator(T("stats-panel") + " .st-row").count();
    const tips = await page.locator(T("stats-panel") + " .st-row[data-tip]").count();
    if (rows < 20 || rows !== tips) fail(`charts: ${tips}/${rows} stat rows have a tip`);
    await page.hover(T("stat-beta"));
    await must(T("tip-bubble"));
    await page.mouse.move(5, 500);
    // Indicators from the menu: bands on price, three oscillators in their own panes.
    await page.click(T("indicators-btn"));
    await must(T("indicator-menu"));
    await page.fill(T("indicator-search"), "boll");
    await page.click(T("add-bb"));
    for (const k of ["rsi", "macd", "stoch"]) {
      await page.click(T("indicators-btn"));
      await page.click(T(`add-${k}`));
    }
    await must(T("legend-rsi"));
    await must(T("legend-macd"));
    await must(T("legend-stoch"));
    await must(T("legend-bb"));
    // Edit a parameter: the label follows and Rust recomputes.
    await page.click(T("legend-rsi") + " .cv-btn >> text=Edit");
    await must(T("indicator-edit"));
    await page.fill(T("param-0"), "21");
    await page.locator(T("param-0")).blur();
    await page.waitForFunction(() => document.querySelector('[data-testid="legend-rsi"]')?.textContent?.includes("RSI (21)"), null, { timeout: 8000 }).catch(() => fail("charts: RSI label did not update to 21"));
    await page.click(T("indicator-edit-close"));
    await page.waitForTimeout(400);
    await shot("charts-indicators");
    // Drawing tools: click on the price pane (fractions of the canvas).
    const box = await page.locator(T("chart-canvas")).boundingBox();
    const at = (fx, fy) => [box.x + box.width * fx, box.y + box.height * fy];
    const click = async (fx, fy) => { const [x, y] = at(fx, fy); await page.mouse.move(x, y); await page.mouse.down(); await page.mouse.up(); };
    const count = async () => Number(await page.locator(T("drawing-count")).innerText());
    const startCount = await count();
    const draw = async (tool, pts, extra) => {
      await page.click(T(`tool-${tool}`));
      for (const [fx, fy] of pts) { await click(fx, fy); await page.mouse.move(...at(fx + 0.01, fy + 0.01)); }
      if (extra) await extra();
    };
    await draw("trend", [[0.1, 0.4], [0.35, 0.2]]);
    await draw("hline", [[0.5, 0.3]]);
    await draw("vline", [[0.6, 0.3]]);
    await draw("ray", [[0.12, 0.3], [0.25, 0.28]]);
    await draw("rect", [[0.4, 0.1], [0.5, 0.2]]);
    await draw("channel", [[0.62, 0.36], [0.8, 0.22], [0.8, 0.3]]);
    await draw("fib", [[0.68, 0.08], [0.9, 0.34]]);
    await draw("fibext", [[0.15, 0.45], [0.25, 0.32], [0.2, 0.4]]);
    await draw("text", [[0.3, 0.05]], async () => { await must(T("draw-text-input")); await page.keyboard.type("breakout watch"); await page.keyboard.press("Enter"); });
    if ((await count()) !== startCount + 9) fail(`charts: expected ${startCount + 9} drawings, got ${await count()}`);
    await page.click(T("tool-measure"));
    await click(0.28, 0.36);
    await click(0.42, 0.44);
    await page.waitForTimeout(300);
    await shot("charts-drawings");
    // Persist per symbol: stored in localStorage, still there after a reload.
    const saved = await page.evaluate(() => JSON.parse(localStorage.getItem("beefmaster.chart.drawings.v1") ?? "{}"));
    if (!saved.SPY || saved.SPY.length < 9) fail("charts: drawings not saved to localStorage");
    // Select + delete one, then undo nothing: count drops by one.
    await page.click(T("tool-cursor"));
    await click(0.95, 0.46); // empty area deselects
    const n0 = await count();
    await page.mouse.click(...at(0.5, 0.3)); // the horizontal line
    await page.keyboard.press("Delete");
    if ((await count()) !== n0 - 1) fail(`charts: Delete should remove the selected drawing (${n0} -> ${await count()})`);
    // Zoom (wheel) and pan (drag); the statistics follow the visible range.
    const rangeHdr = () => page.locator(T("stats-panel") + " h3").nth(1).innerText();
    const hdr0 = await rangeHdr();
    await page.mouse.move(...at(0.5, 0.35));
    await page.mouse.wheel(0, -600);
    await page.waitForTimeout(150);
    await page.mouse.move(...at(0.7, 0.45));
    await page.mouse.down();
    await page.mouse.move(...at(0.4, 0.45), { steps: 6 });
    await page.mouse.up();
    await page.mouse.move(...at(0.45, 0.4));
    await page.waitForFunction((h) => document.querySelectorAll('[data-testid="stats-panel"] h3')[1]?.textContent !== h, hdr0, { timeout: 5000 }).catch(() => fail("charts: statistics did not follow the zoom"));
    await shot("charts-zoom-crosshair");
    await page.dblclick(T("chart-canvas"), { position: { x: box.width * 0.5, y: box.height * 0.9 } });
    // Resize a pane split.
    const sp = await page.locator(T("pane-split-1")).boundingBox();
    if (sp) {
      await page.mouse.move(sp.x + 100, sp.y + 3);
      await page.mouse.down();
      await page.mouse.move(sp.x + 100, sp.y - 120, { steps: 5 });
      await page.mouse.up();
    } else fail("charts: no pane split");
    // Chart types, log scale, compare overlay.
    for (const t of ["ha", "ohlc", "line", "area", "candle"]) {
      await page.selectOption(T("chart-type"), t);
      await page.waitForTimeout(150);
      if (t === "ha") await shot("charts-heikin-ashi");
    }
    await page.check(T("log-toggle"));
    await page.fill(T("compare-input"), "QQQ");
    await page.press(T("compare-input"), "Enter");
    await must(T("compare-clear"));
    await page.waitForTimeout(1200);
    await shot("charts-compare-log");
    await page.click(T("compare-clear"));
    await page.uncheck(T("log-toggle"));
    // Intraday: the last session in 5 minute bars.
    await page.click(T("range-1D"));
    await page.waitForTimeout(2500);
    await shot("charts-1d");
    await page.click(T("range-1Y"));
    await page.waitForTimeout(1200);
  },
  backtest: async () => {
    // <option>s inside a closed <select> are never "visible".
    await must(T("strategy-select") + " option", 20000, "attached");
    // Three catalog strategies, one of them options; one screenshot each, then the default view.
    // A saved blend runs through the same engine and views.
    const blendOpt = page.locator(T("strategy-select") + ' option[value^="blend:"]').first();
    if (await blendOpt.count()) {
      await page.selectOption(T("strategy-select"), await blendOpt.getAttribute("value"));
      await must(T("bt-open-blend"));
      await page.click(T("run-backtest"));
      await must(T("metrics-table") + " tbody tr", 180000);
      await must(T("equity-chart") + " polyline");
      await page.waitForTimeout(300);
      await shot("backtest-blend");
    } else fail("backtest: no blends in the strategy list");
    for (const id of ["golden_cross", "dual_momentum", "iron_condor"]) {
      await page.selectOption(T("strategy-select"), id);
      await page.click(T("run-backtest"));
      await must(T("metrics-table") + " tbody tr", 180000);
      await must(T("equity-chart") + " polyline");
      await page.waitForTimeout(300);
      await shot(`backtest-${id}`);
      console.log("captured backtest", id);
    }
    // A symbol other than the benchmark: a third line, that symbol bought and held.
    await page.selectOption(T("strategy-select"), "golden_cross");
    await page.fill(T("bt-symbols"), "NVDA");
    await page.click(T("run-backtest"));
    await page.waitForFunction(() => document.querySelectorAll('[data-testid="equity-chart"] polyline').length >= 3, null, { timeout: 180000 }).catch(() => fail("backtest: expected strategy, SPY and NVDA buy-and-hold lines"));
    if (!(await page.locator(T("equity-legend")).textContent())?.includes("NVDA bought and held")) fail("backtest: legend should name the held symbol");
    await page.waitForTimeout(300);
    await shot("backtest-hold-line");
    // Advanced sections on a stock strategy with stops and vol-target sizing: charts, trades,
    // robustness (sweep heatmap, walk-forward, Monte Carlo) and compare.
    await page.selectOption(T("strategy-select"), "golden_cross");
    await page.fill(T("risk-stop"), "8");
    await page.fill(T("risk-trail"), "12");
    await page.click(T("run-backtest"));
    await must(T("metrics-table") + " tbody tr", 180000);
    await must(T("drawdown-table") + " tbody tr");
    await must(T("bt-vs-benchmark") + " tr");
    await page.waitForTimeout(300);
    await shot("backtest-summary");
    // Hover: a dot on each line at the cursor and a value tip.
    {
      const box = await page.locator(T("equity-chart")).boundingBox();
      await page.mouse.move(box.x + box.width * 0.55, box.y + box.height * 0.5);
      await must(T("equity-chart-tip"));
      await page.waitForTimeout(200);
      await shot("backtest-hover");
      await page.mouse.move(5, 500);
    }
    await page.click(T("bt-view-charts"));
    await must(T("underwater-chart") + " polygon");
    await must(T("monthly-heat") + " td");
    await must(T("rolling-sharpe-chart") + " polyline", 5000).catch(() => {});
    await page.waitForTimeout(300);
    await shot("backtest-charts");
    await page.locator(T("monthly-heat")).scrollIntoViewIfNeeded();
    await shot("backtest-monthly");
    await page.click(T("bt-view-trades"));
    await must(T("trades-table") + " tbody tr");
    // Hovering a trade traces it on the equity curve: a dot runs from entry to exit.
    await page.locator(T("trades-table") + " tbody tr").first().hover();
    await must(T("trades-chart-mover"));
    await page.waitForTimeout(1000);
    await shot("backtest-trades");
    await page.mouse.move(5, 500);
    await page.click(T("bt-view-robustness"));
    await page.selectOption(T("sweep-y-key"), "risk.stop_loss_pct");
    await page.click(T("run-sweep"));
    await must(T("sweep-heat") + " td", 180000);
    await page.click(T("run-wf"));
    await must(T("wf-folds") + " tbody tr", 180000);
    await page.click(T("run-mc"));
    await must(T("mc-stats") + " tr", 60000);
    await page.waitForTimeout(400);
    await page.locator(T("bt-views")).scrollIntoViewIfNeeded();
    await shot("backtest-robustness-top");
    await page.locator(T("wf-chart")).scrollIntoViewIfNeeded();
    await shot("backtest-robustness-wf");
    await page.locator(T("mc-chart")).scrollIntoViewIfNeeded();
    await shot("backtest-robustness-mc");
    await page.click(T("bt-view-compare"));
    await must(T("compare-table") + " tbody tr");
    await shot("backtest-compare");
    console.log("captured backtest sections");
  },
  research: async () => {
    await must(T("catalog-mic"));
    // Catalog: searchable list on the left, the selected strategy's about page on the right.
    await must(T("catalog-list") + " tbody tr");
    const n = await page.locator(T("catalog-list") + " tbody tr").count();
    if (n < 50) fail(`research: expected the whole catalog in the list, got ${n}`);
    await page.click(T("card-ibs_reversion"));
    await must(T("about-ibs_reversion") + " " + T("about-conclusions") + " li");
    await must(T("about-sources") + " " + T("about-source"));
    await must(T("about-entry") + " h4");
    await shot("research-ibs_reversion");
    // Search and filters narrow the list.
    await page.fill(T("catalog-search"), "condor");
    await page.selectOption(T("filter-category"), "options");
    await must(T("card-iron_condor"));
    const all = await page.locator(T("catalog-list") + " tbody tr").count();
    const first = await page.locator(T("catalog-list") + " tbody tr").first().getAttribute("data-testid");
    if (all >= n || !/condor/.test(first ?? "")) fail(`research: search "condor" should list condors first and narrow the list, got ${first} of ${all}`);
    await page.click(T("card-iron_condor"));
    await must(T("about-iron_condor") + " " + T("about-conclusions") + " li");
    await shot("research-search");
    await page.fill(T("catalog-search"), "");
    await page.selectOption(T("filter-category"), "");
    await page.click(T("card-cash_secured_put"));
    await must(T("about-cash_secured_put") + " " + T("about-sheets"));
  },
  code: async () => {
    await must(T("code-view") + " .cl");
    // <option>s inside a closed <select> are never "visible".
    await must(T("code-strategy") + " option[value=iron_condor]", 20000, "attached");
    await page.selectOption(T("code-strategy"), "iron_condor");
    await must(T("code-view") + " .cl.hl");
    await page.waitForTimeout(400);
    await shot("code-iron_condor");
    await page.selectOption(T("code-strategy"), "golden_cross");
    await must(T("code-view") + " .cl.hl");
    await page.waitForTimeout(400);
  },
  agents: async () => {
    await must(T("agent-cards") + " article");
    await must(T("hive") + " canvas");
    if (process.env.RUN_CYCLE) {
      await page.click(T("run-cycle"));
      // Wait for the cycle to end, not just for the first post.
      await page.waitForFunction((sel) => !document.querySelector(sel)?.textContent?.includes("running"), '[data-testid="run-cycle"]', { timeout: 900000 });
      await must(T("blackboard-feed") + " .post");
    } else if (!(await page.locator(T("blackboard-feed") + " .post").count())) {
      console.warn("warn: blackboard empty (set RUN_CYCLE=1 to run a cycle)");
    }
    await page.waitForTimeout(2500); // let the animals walk to their spots
    await page.click(T("agent-add"));
    await must(T("agent-ed-zoo") + " .zoo-cell");
    const zoo = await page.locator(T("agent-ed-zoo") + " .zoo-cell").count();
    if (zoo !== 100) fail(`agent editor: expected 100 animals, got ${zoo}`);
    await page.click(T("zoo-zebra"));
    await page.waitForTimeout(300);
    await shot("agent-editor");
    await page.keyboard.press("Escape");
    const ents = await page.evaluate(() => window.__bm.entities());
    if (!ents.some((e) => e.team === "research")) fail("hive: researchers missing");
    const mo = ents.find((e) => e.id === "agent-1");
    const desk = (await page.evaluate(() => window.__bm.stations())).find((s) => s.id === "desk-6");
    await page.mouse.move(mo.client.x, mo.client.y);
    await page.mouse.down();
    await page.mouse.move(desk.client.x, desk.client.y, { steps: 10 });
    await page.mouse.up();
    await must(T("chat-banner"));
    await page.waitForTimeout(400);
    await shot("hive-order");
    await page.keyboard.press("Escape");
    await page.waitForTimeout(1500);
    // Agent chat: a centered window over a blurred backdrop (opening only: no CLI turn).
    await page.click(T("chat-agent-2"));
    await must(T("chat-modal") + " " + T("chat-input"));
    await page.waitForTimeout(400);
    await shot("agent-chat");
    await page.keyboard.press("Escape");
    await page.waitForTimeout(200);

    // Camera: wheel zooms around the cursor, dragging the floor pans, fit resets.
    const box = await page.locator(T("hive") + " canvas").boundingBox();
    await page.mouse.move(box.x + box.width * 0.25, box.y + box.height * 0.4);
    for (let i = 0; i < 4; i++) { await page.mouse.wheel(0, -120); await page.waitForTimeout(60); }
    let cam = await page.evaluate(() => window.__bm.camera());
    if (!(cam.z > 1.9 && cam.z <= 4)) fail(`hive: wheel should zoom in, got ${cam.z}`);
    // Pan from an empty spot (the wall strip at the top has no animals).
    const sx = box.x + box.width * 0.5, sy = box.y + 6;
    await page.mouse.move(sx, sy);
    await page.mouse.down();
    await page.mouse.move(sx - 150, sy + 80, { steps: 8 });
    await page.mouse.up();
    const cam2 = await page.evaluate(() => window.__bm.camera());
    if (cam2.x === cam.x && cam2.y === cam.y) fail("hive: dragging the floor should pan");
    await page.waitForTimeout(300);
    await shot("hive-zoom");
    for (let i = 0; i < 30; i++) await page.mouse.wheel(0, 240);
    cam = await page.evaluate(() => window.__bm.camera());
    if (cam.z !== 1) fail(`hive: zoom out should stop at 1 (whole floor), got ${cam.z}`);
    await page.click(T("hive-zoom-in"));
    await page.click(T("hive-zoom-fit"));
    cam = await page.evaluate(() => window.__bm.camera());
    if (cam.z !== 1 || cam.x !== 0) fail("hive: fit should reset the view");

    // Switching tabs keeps everyone where they were (no walk in from the door).
    const before = Object.fromEntries((await page.evaluate(() => window.__bm.entities())).map((e) => [e.id, e]));
    const t0 = Date.now();
    await page.click(T("tab-monitor"));
    await page.waitForTimeout(400);
    await page.click(T("tab-agents"));
    await must(T("hive") + " canvas");
    await page.waitForTimeout(150);
    const after = await page.evaluate(() => window.__bm.entities());
    // Walking speed is 34 px/s: anything farther than that is a reset (e.g. back to the door).
    const walk = (34 * (Date.now() - t0)) / 1000 + 4;
    const jumped = after.filter((e) => before[e.id] && Math.hypot(e.x - before[e.id].x, e.y - before[e.id].y) > walk);
    if (jumped.length) fail(`hive: agents moved across a tab switch: ${jumped.map((e) => e.id).join(", ")}`);

    // No Claude attached: everyone is unemployed, and clicking one gets a refusal.
    await page.route("**/api/connections", (r) => r.fulfill({ json: { ok: [{ id: "claude_cli", label: "Claude CLI", parent: "agents", state: "missing", detail: "claude not found", fix: null }] } }));
    await page.click(T("tab-monitor"));
    await page.click(T("tab-agents"));
    await must(T("hive") + " canvas");
    await page.waitForTimeout(1500);
    // Click whichever agent stands clear of the helper and the board; retry once if it walked off.
    let said = [];
    for (let i = 0; i < 3 && !said.length; i++) {
      const ents2 = await page.evaluate(() => window.__bm.entities());
      const who = ents2.find((e) => e.team === "trading") ?? ents2[0];
      await page.mouse.click(who.client.x, who.client.y);
      await page.waitForTimeout(300);
      said = await page.evaluate(() => window.__bm.saying());
      if (!said.length) console.warn("hive click missed", who.id, JSON.stringify(who.client), await page.evaluate(() => window.__bm.selected()));
    }
    if (!said.length) fail("hive: an unemployed agent should answer a click with a refusal");
    await shot("hive-unemployed");
    await page.unroute("**/api/connections");
  },
  lab: async () => {
    // Research agents: 7 cards, 5 enabled by default (lead Opus/medium, researchers Sonnet/high, Zefa Opus/max).
    await must(T("research-agents") + " article");
    const n = await page.locator(T("research-agents") + " article").count();
    if (n !== 7) fail(`lab: expected 7 research agent cards, got ${n}`);
    await must(T("ragent-team-research-2"));
    await must(T("rctx-research-2-cap"));
    // Dictate a research goal (fake microphone, see the chat steps below); needs a model.
    await must(T("research-goal-mic"));
    await page.waitForTimeout(500);
    if (!(await page.locator(T("research-goal-mic")).evaluate((b) => b.classList.contains("off")))) {
      const goal = await page.inputValue(T("research-goal"));
      await page.fill(T("research-goal"), "");
      await page.click(T("research-goal-mic"));
      await must(T("research-goal-mic") + ".rec");
      await page.waitForTimeout(1500);
      await page.locator(".lab-run").screenshot({ path: `${OUT}/lab-goal-mic-recording.png` });
      await page.waitForTimeout(2500);
      await page.click(T("research-goal-mic"));
      await page.waitForFunction((sel) => /fellow americans/i.test(document.querySelector(sel)?.value ?? ""), T("research-goal"), { timeout: 30000 })
        .catch(() => fail("speech: no transcript in the research goal"));
      console.log(`speech (lab goal): "${await page.inputValue(T("research-goal"))}"`);
      await page.locator(".lab-run").screenshot({ path: `${OUT}/lab-goal-mic-text.png` });
      await page.fill(T("research-goal"), goal);
    }
    await page.waitForTimeout(500);
    await shot("lab-crew");
    // Library: needs at least one document (run a research round first, see README).
    await page.click(T("lab-view-library"));
    const rows = T("library-list") + ' tbody tr[data-testid^="doc-row-"]';
    await page.waitForSelector(rows, { timeout: 8000 }).catch(() => {});
    if (!(await page.locator(rows).count())) {
      console.warn("warn: Library is empty (run a research round to fill it)");
    } else {
      await shot("lab-library");
      await page.locator(rows + " button.doc-link").first().click();
      await must(T("doc-sheet"));
      await must(T("doc-chart") + " polyline");
      await page.waitForTimeout(300);
      await shot("lab-document");
      await page.locator(T("doc-sheet") + " .writeup").first().scrollIntoViewIfNeeded();
      await page.waitForTimeout(200);
      await shot("lab-document-writeup");
      // Sources: data and method derived for every paper, plus the author's citations.
      await must(T("doc-sources") + " li");
      await page.locator(T("doc-sources")).scrollIntoViewIfNeeded();
      await page.waitForTimeout(200);
      await shot("lab-document-sources");
      // Save PDF goes through a Blob download, which must work under the Tauri CSP.
      const [dl] = await Promise.all([page.waitForEvent("download", { timeout: 15000 }), page.click(T("doc-save-pdf"))]);
      const path = await dl.path();
      const { readFileSync } = await import("node:fs");
      const head = readFileSync(path).subarray(0, 8).toString("latin1");
      if (!dl.suggestedFilename().endsWith(".pdf") || !head.startsWith("%PDF-")) fail(`lab: bad PDF download ${dl.suggestedFilename()} ${head}`);
      else console.log("PDF download ok:", dl.suggestedFilename());
      await page.click(T("doc-back"));
    }
    await page.click(T("lab-view-crew"));
  },
  profiles: async () => {
    await must(T("profile-page"));
    const n = await page.locator(T("profile-list") + " .prof-item").count();
    if (n !== 12) fail(`profiles: expected 12 agents, got ${n}`);
    await must(T("profile-skill") + " h4");
    await must(T("sprite-research-1") + " rect");
    // A trading agent's profile: paper account in the track record, then back to the lead.
    await page.click(T("profile-agent-3"));
    await must(T("profile-stats") + " .stat");
    await page.waitForTimeout(300);
    await shot("profiles-trading");
    await page.click(T("profile-research-6"));
    await page.waitForTimeout(300);
    await shot("profiles-strike");
    await page.click(T("profile-research-1"));
    await page.waitForTimeout(300);
  },
  education: async () => {
    await must(T("edu-cards") + " article");
    const n = await page.locator(T("edu-cards") + " article").count();
    if (n < 12) fail(`education: expected 12 concept cards, got ${n}`);
  },
};

// ONLY=backtest,charts limits the run to those tabs (the rest of the script is skipped then).
const only = process.env.ONLY?.split(",").filter(Boolean);
for (const [name, ready] of Object.entries(tabs)) {
  if (only && !only.includes(name)) continue;
  await page.click(T(`tab-${name}`));
  await must(T(`tab-${name}`) + ".active");
  await ready();
  await shot(name);
  console.log("captured", name);
}

// Tab bar close-ups (2x) in both themes and each Tab icons mode; it must fit at 1280 px without
// compacting, and at the 1100 px minimum window it compacts (inactive tabs show only their icon).
if (!only || only.includes("tabbar")) {
  const p2 = await browser.newPage({ viewport: { width: 1280, height: 400 }, deviceScaleFactor: 2 });
  p2.on("pageerror", (e) => errors.push(String(e)));
  if (process.env.API_PORT) {
    await p2.route("http://127.0.0.1:1421/**", (r) => r.continue({ url: r.request().url().replace(":1421", `:${process.env.API_PORT}`) }));
  }
  await p2.goto(BASE);
  const bar = async (name, width, patch) => {
    await p2.evaluate((patch) => {
      const k = "beefmaster.settings.v1";
      localStorage.setItem(k, JSON.stringify({ ...JSON.parse(localStorage.getItem(k) || "{}"), ...patch }));
    }, patch);
    await p2.setViewportSize({ width, height: 400 });
    await p2.reload();
    await p2.waitForSelector(T("tab-monitor") + ".active");
    await p2.waitForTimeout(300);
    const m = await p2.evaluate(() => {
      const n = document.querySelector('[data-testid="tabs"]');
      return { over: n.scrollWidth > n.clientWidth, compact: n.classList.contains("compact") };
    });
    if (m.over) fail(`tab bar overflows at ${width}px (${name})`);
    await p2.screenshot({ path: `${OUT}/${name}.png`, clip: { x: 0, y: 0, width, height: 72 } });
    console.log("captured", name, JSON.stringify(m));
    return m;
  };
  const dark = await bar("tabbar-dark", 1280, { theme: "dark", tabIcons: "both", startTab: "Monitor" });
  if (dark.compact) fail("tab bar: icons + labels should fit at 1280 px");
  await bar("tabbar-light", 1280, { theme: "light" });
  await bar("tabbar-icons-only", 1280, { tabIcons: "icons" });
  await bar("tabbar-labels-only", 1280, { tabIcons: "labels" });
  const narrow = await bar("tabbar-compact", 1100, { theme: "dark", tabIcons: "both" });
  if (!narrow.compact) fail("tab bar: expected compact mode at 1100 px");
  await p2.close();
}

if (only) {
  if (errors.length) fail(`console/page errors: ${[...new Set(errors)].join(" | ")}`);
  await browser.close();
  process.exit(failed ? 1 : 0);
}

// Helper: bottom-right buddy; its chat opens floating over the app (opening only, no CLI turn).
await page.click(T("tab-monitor"));
await must(T("helper"));
// Hover: a preset reaction with a speech bubble (no model call).
await page.hover(T("helper"));
await must(T("helper-say"));
await page.waitForTimeout(300);
await shot("helper-hover");
// Drag: it moves and remembers the spot.
{
  const b = await page.locator(T("helper")).boundingBox();
  await page.mouse.move(b.x + 24, b.y + 24);
  await page.mouse.down();
  await page.mouse.move(b.x - 300, b.y - 200, { steps: 8 });
  await page.mouse.up();
  const a = await page.locator(T("helper")).boundingBox();
  if (Math.abs(a.x - (b.x - 324)) > 6 || Math.abs(a.y - (b.y - 224)) > 6) fail(`helper drag: expected to move, got ${JSON.stringify(a)}`);
  if (!(await page.evaluate(() => localStorage.getItem("beefmaster.helper.pos")))) fail("helper drag: position not saved");
  await page.waitForTimeout(500);
  await page.evaluate(() => localStorage.removeItem("beefmaster.helper.pos"));
  await page.reload();
  await must(T("helper"));
}
await page.click(T("helper"));
await must(".chatwin.float " + T("chat-input"));
await page.waitForTimeout(400);
await shot("helper");
// Speech to text in the chat: the mic records (the fake microphone plays the JFK clip), then
// the transcript lands in the box. Needs a model downloaded into bm-server's home
// (Settings > Speech); without one only the "download first" state is checked.
{
  const input = ".chatwin.float " + T("chat-input");
  await must(T("chat-mic"));
  await page.waitForTimeout(500);
  if (await page.locator(T("chat-mic")).evaluate((b) => b.classList.contains("off"))) {
    console.log("speech: no model downloaded, recording skipped");
  } else {
    await page.click(T("chat-mic"));
    await must(T("chat-mic") + ".rec");
    await must(T("dictation-hud"));
    await page.waitForTimeout(2000);
    await shot("chat-mic-recording");
    console.log("captured chat-mic-recording");
    await page.waitForTimeout(9500);
    const t0 = Date.now();
    await page.click(T("chat-mic"));
    await page.waitForFunction((sel) => /ask not what your country/i.test(document.querySelector(sel)?.value ?? ""), input, { timeout: 30000 })
      .catch(() => fail("speech: no transcript in the chat box"));
    console.log(`speech: "${await page.inputValue(input)}" (${Date.now() - t0} ms after stop)`);
    await shot("chat-mic-text");
    await page.fill(input, "");
  }
}
await page.click(T("helper"));
await page.click(T("tab-education"));

// Education: expand every concept page; drive the 3D surface (hover, rotate, zoom, switch Greek).
const pages = ["orders", "indexes", "volatility", "options", "greeks", "iv-rv", "strategies", "sizing", "defined-risk", "backtesting", "portfolio", "surface3d"];
for (const id of pages) {
  await page.click(T("edu-back")).catch(() => {});
  await page.click(T(`edu-expand-${id}`));
  await must(T(`edu-page-${id}`));
  // Every demo must draw something (an SVG with shapes, or the 3D canvas), not just mount.
  await must(T(`edu-page-${id}`) + " svg path, " + T(`edu-page-${id}`) + " svg rect, " + T(`edu-page-${id}`) + " canvas", 20000, "attached");
  if (id !== "surface3d") await page.waitForTimeout(700);
  if (id === "surface3d") {
    const c = T("surface-canvas");
    await must(c);
    await page.waitForTimeout(1500);
    const box = await page.locator(c).boundingBox();
    const mid = { x: box.x + box.width * 0.5, y: box.y + box.height * 0.55 };
    await page.mouse.move(mid.x, mid.y);
    await must(T("surface-tip"), 5000);
    console.log("3D hover:", (await page.textContent(T("surface-tip"))).replace(/\s+/g, " "));
    // rotate, zoom
    await page.mouse.move(box.x + 120, box.y + 250);
    await page.mouse.down();
    await page.mouse.move(box.x + 260, box.y + 280, { steps: 8 });
    await page.mouse.up();
    await page.mouse.move(mid.x, mid.y);
    await page.mouse.wheel(0, -300);
    await page.waitForTimeout(300);
    // park the pointer on the surface so the shot shows the hover marker and tooltip
    for (const [fx, fy] of [[0.5, 0.6], [0.55, 0.5], [0.45, 0.55], [0.6, 0.62], [0.4, 0.5]]) {
      await page.mouse.move(box.x + box.width * fx, box.y + box.height * fy);
      await page.waitForTimeout(150);
      if (await page.isVisible(T("surface-tip"))) break;
    }
    await shot("education-surface3d");
    await page.selectOption(T("s3d-strategy"), "straddle");
    await page.selectOption(T("s3d-metric"), "theta");
    await page.waitForTimeout(1200);
    await shot("education-surface3d-theta");
    // The same grid in 2D: price curves at a few dates, and a heat map with hover readouts.
    await page.click(T("s3d-mode-2d"));
    await must(T("surface2d-curves") + " path.ln");
    await must(T("surface2d-heat") + " rect");
    const cv = await page.locator(T("surface2d-curves")).boundingBox();
    await page.mouse.move(cv.x + cv.width * 0.55, cv.y + cv.height * 0.5);
    await must(T("surface2d-read"), 5000);
    const hm = await page.locator(T("surface2d-heat")).boundingBox();
    await page.mouse.move(hm.x + hm.width * 0.4, hm.y + hm.height * 0.3);
    await page.waitForTimeout(200);
    if (!(await page.textContent(T("surface2d-cell")))?.includes("days left")) fail("surface 2D: heat map hover should read out the cell");
    await shot("education-surface2d");
    await page.click(T("s3d-mode-3d"));
    await page.selectOption(T("s3d-strategy"), "condor");
    await page.selectOption(T("s3d-metric"), "pnl");
    await page.click(T("s3d-reset"));
    await page.waitForTimeout(800);
  }
  await shot(`education-${id}`);
  console.log("captured", `education-${id}`);
  // Every option diagram also has a 3D view of the same position; the sliders redraw it.
  const view3d = { options: ["basics-view", "basics-vol"], greeks: ["greek-view", "greek-vol"], strategies: ["strat-view", "strat-vol"] }[id];
  if (view3d) {
    const sig = () => page.evaluate(() => document.querySelector('[data-testid="surface-canvas"]')?.toDataURL());
    await page.click(T(`${view3d[0]}-3d`));
    await must(T("surface-canvas"));
    await page.waitForTimeout(1500);
    const before = await sig();
    await page.locator(T(view3d[1])).fill("70");
    await page.waitForTimeout(1500);
    if (before === (await sig())) fail(`education ${id}: the 3D view should redraw when a slider moves`);
    await page.locator(T("surface-canvas")).scrollIntoViewIfNeeded();
    await shot(`education-${id}-3d`);
    await page.click(T(`${view3d[0]}-2d`));
    await must(T(`edu-page-${id}`) + " svg path");
  }
}
await page.click(T("edu-back"));
await shot("education-home");

// Settings dialog, then light theme and the ALPHAZEFA font on a few tabs.
const setTheme = async (opts) => {
  await page.click(T("open-settings"));
  await must(T("settings"));
  for (const id of opts) await page.click(T(id));
};
await setTheme([]);
await page.waitForTimeout(300);
await shot("settings");
console.log("captured settings");
await page.click(T("settings-sound"));
await must(T("set-soundVolume"));
await page.click(T("set-sound-play-notify"));
await shot("settings-sound");
console.log("captured settings-sound");
await page.click(T("settings-speech"));
await must(T("speech-models") + " " + T("speech-model-parakeet-v2"));
await must(T("set-speech-mic"));
await page.waitForTimeout(300);
await shot("settings-speech");
console.log("captured settings-speech");
await page.click(T("settings-appearance"));
await page.click(T("set-theme-light"));
await page.click(T("settings-close"));
for (const name of ["news", "monitor", "trade", "analyze", "watchlist", "charts", "agents", "lab", "profiles", "research", "blend", "code", "system"]) {
  await page.click(T(`tab-${name}`));
  await must(T(`tab-${name}`) + ".active");
  await page.waitForTimeout(name === "agents" ? 2500 : name === "charts" ? 1500 : 800);
  await shot(`${name}-light`);
  console.log("captured", `${name}-light`);
}
// Lab document in light theme: the sheet and its chart must follow the theme.
await page.click(T("tab-lab"));
await page.click(T("lab-view-library"));
await page.waitForSelector(T("library-list") + ' tbody tr[data-testid^="doc-row-"]', { timeout: 8000 }).catch(() => {});
if (await page.locator(T("library-list") + ' tbody tr[data-testid^="doc-row-"]').count()) {
  await page.locator(T("library-list") + " button.doc-link").first().click();
  await must(T("doc-chart") + " polyline");
  await page.waitForTimeout(300);
  await shot("lab-document-light");
  console.log("captured lab-document-light");
  await page.click(T("doc-back"));
}
await page.click(T("lab-view-crew"));
// Education in light theme: the 3D canvas must re-read its colors.
await page.click(T("tab-education"));
await must(T("edu-home"));
await shot("education-home-light");
for (const id of ["surface3d", "strategies"]) {
  await page.click(T(`edu-expand-${id}`));
  await must(T(`edu-page-${id}`));
  await page.waitForTimeout(id === "surface3d" ? 1500 : 800);
  await shot(`education-${id}-light`);
  console.log("captured", `education-${id}-light`);
  await page.click(T("edu-back"));
}
await setTheme(["set-theme-dark", "set-font-alphazefa"]);
await page.click(T("settings-close"));
await page.click(T("tab-monitor"));
await page.waitForTimeout(800);
await shot("monitor-alphazefa");
console.log("captured monitor-alphazefa");

if (errors.length) fail(`console/page errors:\n  ${[...new Set(errors)].join("\n  ")}`);
await browser.close();
if (failed) process.exit(1);
console.log(JSON.stringify({ out: OUT, errors: 0 }));
