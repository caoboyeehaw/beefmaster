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
    await page.click(T("mode-vertical"));
    await must(T("ticket-legs") + " tbody tr td.r");
    await must(T("risk-chart-trade") + " polyline");
    await must(T("risk-check"));
  },
  analyze: async () => {
    await must(T("chain-grid") + " tbody tr td.clk");
    const asks = page.locator(T("chain-grid") + " tbody td.clk");
    const n = await asks.count();
    // two legs near the money: buy one call ask, sell a further call bid
    await asks.nth(Math.floor(n / 4) * 1 + 1).click();
    await asks.nth(Math.floor(n / 4) * 1 + 8).click();
    await must(T("risk-chart") + " polyline");
    await must(T("risk-stats"));
    await page.click(T("calc-run"));
    await must(T("calc-out"));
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
      await must(T("blackboard-feed") + " .post", 600000);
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

if (errors.length) fail(`console/page errors:\n  ${[...new Set(errors)].join("\n  ")}`);
await browser.close();
if (failed) process.exit(1);
console.log(JSON.stringify({ out: OUT, errors: 0 }));
