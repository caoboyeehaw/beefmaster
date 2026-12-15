# Beefmaster, agent instructions

Be concise. Do the work, prove it, stop. Read `docs/ARCHITECTURE.md` first.

## Rules
- Paper money only. Never add a real-money order path or a live broker host. `bm-alpaca` talks to Alpaca's paper host only (a test enforces it).
- Risk limits live in `bm-risk` code, never in prompts. Every order goes through `PaperBroker::submit`.
- `bm-agents` never calls the broker or sees credentials; it returns proposals.
- Never pass `--bare` to `claude`; never implement or proxy Claude login.
- Shared Rust types derive `ts_rs::TS` + `#[ts(export)]`; `cargo test` regenerates `apps/desktop/src/lib/bindings` (never hand-edit).
- The UI reaches Rust only through `AppService::dispatch` (Tauri `call`, or `bm-server` `POST /api/<cmd>` returning `{ok}` / `{error}`).
- UI is flat and square, VS Code fonts (ALPHAZEFA optional in Settings), no shadows, no left stripes: `pnpm check:ui`. Colors come from CSS variables so dark/light themes work; canvas code reads them (`hive/palette.ts`, `Candles.tsx`).
- Post research reports and progress (what strategies worked, what didn't, evidence, PR) as GitHub issues labelled `research report`, using `.github/ISSUE_TEMPLATE/research-report.md`. Every report is a new issue (`Research report: round <N>, <topic>`); never post a report as a comment on an earlier issue. Every report must include charts as proof of work: run `bm-lab report`, push the SVGs in `docs/lab/report/`, and embed them with `--image-base https://raw.githubusercontent.com/caoboyeehaw/beefmaster/<sha> --issue-out <file>`.
- `pnpm preview` sends the Tauri CSP: a CSP error in screenshots is a bug in the desktop app too.

## Verify before you say done
```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```
```bash
pnpm typecheck && pnpm check:ui && pnpm build
```
UI changes: run `bm-server` + `pnpm preview`, then `pnpm screenshots` and look at `docs/screenshots/`.
