// UI style guard (DESIGN.md "UI rules"). Fails on patterns Daniel ruled out:
// colored stripes on the left edge of boxes, rounded corners, drop shadows, pixel fonts.
// Run: pnpm check:ui
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

const ROOT = "apps/desktop/src";
const RULES = [
  // A neutral pane divider (var(--line)) is fine; a colored left stripe is not.
  [/border-left(-color)?\s*:(?![^;]*var\(--line\))/, "no colored stripes on the left of boxes"],
  [/box-shadow\s*:\s*inset\s+-?[1-9]/, "no inset left/right accent shadows"],
  [/box-shadow\s*:(?!\s*none)/, "no shadows: the UI is flat"],
  [/border-radius\s*:(?!\s*0\s*[;}])/, "square corners only"],
  [/fontsource|Silkscreen|VT323|Press Start/i, "no pixel fonts: text uses VS Code's font stacks"],
];
const files = [];
const walk = (d) => {
  for (const f of readdirSync(d)) {
    const p = join(d, f);
    if (statSync(p).isDirectory()) walk(p);
    else if (/\.(css|tsx?)$/.test(f) && !p.includes("bindings")) files.push(p);
  }
};
walk(ROOT);
let bad = 0;
for (const f of files) {
  readFileSync(f, "utf8").split("\n").forEach((line, i) => {
    for (const [re, why] of RULES)
      if (re.test(line)) {
        console.error(`${f}:${i + 1}: ${why}\n    ${line.trim()}`);
        bad++;
      }
  });
}
if (bad) process.exit(1);
console.log(`check:ui ok (${files.length} files)`);
