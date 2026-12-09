// Grounding screenshots + smoke checks for the UI.
//
//   cargo run -p bm-app --bin bm-server        # real backend on 127.0.0.1:1421
//   pnpm build && pnpm preview                 # serves http://localhost:1420
//   pnpm screenshots                           # writes docs/screenshots/<tab>.png
//
// First run on a new machine: `pnpm exec playwright install chromium`.
// Env: BASE_URL (default http://localhost:1420), OUT (default docs/screenshots),
//      CHROMIUM_PATH (use an existing Chromium), RUN_CYCLE=1 (run one agent cycle first;
//      needs the `claude` CLI and spends tokens).
// Fails (exit 1) on page errors / console errors or when an expected element never appears.
import { mkdirSync } from "node:fs";
import { chromium } from "playwright";

const BASE = process.env.BASE_URL ?? "http://localhost:1420";
const OUT = process.env.OUT ?? "docs/screenshots";
mkdirSync(OUT, { recursive: true });

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH || undefined,
  args: ["--use-gl=swiftshader", "--enable-unsafe-swiftshader"],
  ignoreDefaultArgs: ["--hide-scrollbars"], // show scrollbars as the desktop app does
});
const page = await browser.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 });
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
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
  monitor: async () => {
    await must(T("accounts-grid") + " button");
    await must(T("journal-feed"));
    await page.waitForTimeout(500);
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
  charts: async () => {
    await must(T("candles") + " canvas");
    await page.waitForTimeout(800);
  },
  backtest: async () => {
    // <option>s inside a closed <select> are never "visible".
    await must(T("strategy-select") + " option", 20000, "attached");
    // Three catalog strategies, one of them options; one screenshot each, then the default view.
    for (const id of ["golden_cross", "dual_momentum", "iron_condor"]) {
      await page.selectOption(T("strategy-select"), id);
      await page.click(T("run-backtest"));
      await must(T("metrics-table") + " tbody tr", 180000);
      await must(T("equity-chart") + " polyline");
      await page.waitForTimeout(300);
      await shot(`backtest-${id}`);
      console.log("captured backtest", id);
    }
  },
  research: async () => {
    await must(T("catalog-cards") + " article");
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
    await page.waitForTimeout(2500); // let the Clawds walk to their spots
  },
};

for (const [name, ready] of Object.entries(tabs)) {
  await page.click(T(`tab-${name}`));
  await must(T(`tab-${name}`) + ".active");
  await ready();
  await shot(name);
  console.log("captured", name);
}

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
await page.click(T("set-theme-light"));
await page.click(T("settings-close"));
for (const name of ["monitor", "trade", "analyze", "charts", "agents"]) {
  await page.click(T(`tab-${name}`));
  await must(T(`tab-${name}`) + ".active");
  await page.waitForTimeout(name === "agents" ? 2500 : name === "charts" ? 1500 : 800);
  await shot(`${name}-light`);
  console.log("captured", `${name}-light`);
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
