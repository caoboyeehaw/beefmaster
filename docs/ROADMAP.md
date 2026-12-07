# Roadmap

Nothing here starts until [Anthro²](https://github.com/caoboyeehaw/anthro-bit) can drive the build.

| Phase | Scope | Exit criteria |
|---|---|---|
| **B0: research** | Data sources, broker API, thesis schema, risk rules, evaluation method | Written spec + backtest harness design |
| **B1: risk engine first** | Deterministic risk engine + broker adapter (paper), exhaustively tested | 100% branch coverage on rules; kill switch drills |
| **B2: data + journal** | Snapshotter, R2 bundles, D1 journal, dashboard skeleton | Reproducible snapshots by hash |
| **B3: single-model loop** | One analyst + verifier, paper only | A month of clean paper runs, zero rule violations |
| **B4: ensemble** | Multiple providers via AI Gateway, OSS screening, reconciliation | Measured vs baselines over ≥ 3 months |
| **B5: small real money** | Live stocks, tiny size, manual unlock | Only if B4 clears VISION's success criteria |
| **B6: options (maybe)** | Defined-risk vertical spreads (the 2023 goal), backtested | Separate review; never margin |

Each phase is built by an Anthro² crew, and each phase's work is verified by fresh verifiers
against real artifacts (backtest reports, paper-trade journals), not by the model that wrote it.
