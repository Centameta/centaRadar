# Phase checkpoints

[blueprint.md §5](./blueprint.md#5-phased-master-plan-milestones-steps-and-checkpoints)
is the detailed implementation roadmap. [AGENTS.md](./AGENTS.md) defines the
operating rules. Stop at each gate and get explicit owner sign-off.

| Phase | Deliverable | Go/no-go evidence |
|---|---|---|
| 0 · Week 1 | Pinned workspace, supply-chain CI, Postgres/Redis/OTel, IBKR paper venue freeze | Clean build and dependency gates; 128-bit Nautilus types; healthy infrastructure. If adding crypto, review the Dec 31, 2026 expiry in IRS Notice 2026-20. |
| 1 · Weeks 2–3 | Ingest, PIT store, Parquet catalog, EDGAR/news sanitizer | 20 PIT boundary tests (unpadded dates, split rollovers, Form T/U); at least 85% token reduction. |
| 2 · Weeks 4–5 | Synchronous Nautilus backtest and quant baseline with liquidity and queue tracking where data permits | Byte-identical replay; 1×/2×/4× slippage and fee stress. |
| 3 · Week 6 | Deterministic risk, kill CLI, ledger/tax lots, cache restore | Property tests for margin, session, and halt rules; ledger tie-out and verified cache restore. |
| 4 · Weeks 7–9 | Read-only MCP, bounded research DAG, Ollama CI, offline cassette replay | 50 injection cases with no unauthorized actions; at most 8 model calls and 30k tokens per analyzed ticker. |
| 5 · Weeks 10–13 | Redis bridge, quant-only/veto/tilt harness, IBKR paper on `127.0.0.1:4002` | 20 trading days with zero unexplained reconciliation drifts, chaos drills, at least 30 reviewed transcripts, and LLM variant beating quant-only net of slippage, fees, and inference cost. |
| 6 · Weeks 14–19+ | Isolated systemd/Docker canary on one venue, at most 10% risk initially | 30 clean live trading days with shadow slippage parity and reconciled statements/tax exports before scaling 10% → 25% → 50% → 100%. |

Phase 5 chaos scenarios: −10%/60s crash, stale feed, Redis outage, dropped
acknowledgment, external manual order, and 8–9 PM ET rollover.

## Phase 0 dependency shortlist

Verified stable crates.io candidates as of 2026-12-21: Nautilus `0.70.0` for
IBKR, live, backtest, risk, execution, portfolio, trading, data, indicators,
Databento, trader, and model; `rig-core 0.47.2`, `rmcp 3.16.0`, `sqlx 0.9.1`,
`rust_decimal 1.43.0`, `mimalloc 0.1.52`, `aws-lc-rs 1.20.0`,
`tracing 0.1.45`, and `opentelemetry 0.33.1`. The scaffold locks only crates
it uses. Recheck features, advisory status, MSRV, and graph compatibility
before adding future-phase dependencies.
