You are initializing a brand-new, standalone pure-Rust agentic trading repository at `centaRadar` ("centaRadar") targeting Interactive Brokers (US equities first) via NautilusTrader v2 Rust crates (`nautilus-*` from crates.io) combined with validated multi-agent research *patterns* from TradingAgents.

Two read-only reference clones exist outside this repo:
- `/nautilus_trader` (inspect real Rust APIs, `nautilus-interactive-brokers` examples, `LiveNode`, `BacktestNode`, `MessageBus`, `CacheConfig`, `ParquetDataCatalog`, and reconciliation types before writing code)
- `/TradingAgents` (reference ONLY for Markdown research skill patterns, citation/dedup ideas, and debate/settlement designs—do NOT copy Python runtime, LangGraph, `yfinance`, `stockstats`, or ChromaDB)

Never treat either reference repo as the project base, never copy/modify files inside `~/refs/`, and never clone upstream git URLs into `Cargo.toml`.

## Architecture to Establish (Two-Plane Pure-Rust System)

Organize a single Cargo workspace (`edition = "2024"`, pinned `rust-version = "1.100"` in `rust-toolchain.toml`) enforcing a hard OS-process and privilege boundary:

- **Plane A (Deterministic Execution Plane)** — owns market data, indicator state, strategy fusion, hard owner-set risk limits, reconciliation, and audit logging. Strictly synchronous in backtest replay paths; NO LLM calls, NO network I/O inside `DataActor` callbacks, NO direct `tokio` in `trader-strategy`.
- **Plane B (Agentic Research Plane)** — async Tokio daemon using `rig-core` + `rmcp` (official Rust MCP SDK). Holds ZERO brokerage/IBKR credentials, ZERO exchange SDKs, ZERO `nautilus-execution`/`nautilus-live` dependencies. Publishes schema-validated, HMAC-SHA256-signed `ResearchSignalV1` events into Plane A over Redis Streams wired to NautilusTrader's `MessageBus`.

Create these 9 workspace crates with clean minimal compilable modules and strict dependency boundaries:
1. `crates/trader-domain` — Shared wire DTOs (`ResearchSignalV1`, `AnalystMemoV1`, `PointerId`, `MarketRegime`, `RiskDecision`, `RunSettings`, `TerminalState`, `SignalEnvelope` registry trait). Zero `tokio`, zero `rig-core`, zero `nautilus-*` runtime deps.
2. `crates/trader-ingest` — Plane B. `FeedNormalizer` trait for pluggable feeds (REST/WS/files), shared token-bucket rate limiters (SEC EDGAR capped at 8 req/s with truthful `User-Agent`, Finnhub, Tiingo, optional Databento/Massive/FRED), UTC nanosecond 3-timestamp PIT records (`event_period_end`, `published_or_accepted_ts_ns`, `ingested_ts_ns`), XBRL tag-alias normalizer, HTML/ad/hidden-text sanitizer producing cleaned extracts + content-addressed `PointerId` hashes.
3. `crates/trader-pit-store` — Plane B. Immutable raw blob store, PostgreSQL PIT metadata schema/migrations, Arrow/Parquet writer compatible with `ParquetDataCatalog` (`Timestamp(Nanosecond, UTC)`), server-side `as_of_ts_ns` enforcement on every read.
4. `crates/trader-mcp` — Plane B. `rmcp` MCP server exposing strictly read-only PIT tools (`get_filing_index`, `read_pointer_chunk`, `get_xbrl_series`, `get_news_extracts`, `get_macro_vintage`, `get_indicator_snapshot`, `query_past_decisions`, async `submit_deep_parse`/`check_status`) using Memory Pointers and Async `handleId`. Zero order-routing access.
5. `crates/trader-agents` — Plane B. Deterministic finite-state DAG (NOT an autonomous open-ended loop): zero-LLM deterministic triage gate, 4 parallel specialist analysts via `rig-core` (quick tier, `max_tool_rounds = 6`, `DebounceHook`, explicit terminal states: `SUCCESS`, `NOT_YET_PUBLISHED`, `NO_DATA_AVAILABLE`, `FAILED`), 1-round Bull/Bear debate (`max_debate_rounds = 1`, `max_risk_rounds = 0`), stronger-tier Research Manager, SHA-hashed Markdown research skill loader (`skills/`), `<untrusted_data>` fencing, deterministic post-LLM verification of cited `PointerId`s and `>= 2` distinct `source_classes`, Postgres + Tantivy/FTS BM25 decision log (NO ChromaDB), API-key + Ollama provider abstraction, OpenTelemetry tracing (`trace_id = run_id`).
6. `crates/trader-strategy` — Plane A. Pure-Rust `Strategy` structs (`StrategyCore`, `DataActor`, `nautilus_strategy!`), `nautilus-indicators` circular buffers, `ResearchSignalV1` decoder, quant + LLM fusion (quant-only / veto / tilt). NO direct `tokio`, NO network I/O, NO LLM calls.
7. `crates/trader-risk` — Plane A. Deterministic owner-set pre-trade checks loaded from `config/risk.toml` (never LLM-editable): FINRA Rule 4210 intraday margin excess (`IML`) + 25% maintenance cushion + $2,000 leverage floor + configurable legacy PDT transition flag (phase-in through Oct 20, 2027), US equities 23/5 overnight rules (limit-only, block 7:55–9:05 PM ET rollover/NMS pause, separate 8 PM TRF/CAT vs 9 PM SIP rollovers, Form T/U exclusion from RTH OHLC, UTP LULD `G`/`H`, carried-over halt/SSR states, 9 corporate-action halts), spread/quote-staleness caps, max notional/daily loss/drawdown kill switches, order-rate throttle, signal TTL & `>= 2` corroboration check.
8. `crates/trader-ledger` — Shared. Append-only PostgreSQL execution audit log, post-close holiday-aware settlement scorer, and wallet-by-wallet crypto tax-lot ledger ready for IRS Form 1099-DA / Form 8949 (`covered_2026_flag`, `transfer_link_id`, `lot_method`, fees in USD FMV).
9. `crates/trader-app` — Binaries: `agentic-backtest` (sync, no `rig-core`), `agentic-researchd` (Plane B async), `agentic-live` (single `LiveNode` per process, only binary permitted to load IBKR creds), `agentic-kill` (out-of-band emergency cancel/flatten/lock CLI).

## Critical Dependency & Version Verification Task (Do This FIRST)

NautilusTrader publishes standalone Rust crates on crates.io using independent `0.x` semver (NEVER request `"2.0.0"`), and mismatched minor versions duplicate `nautilus-core`/`nautilus-model` types:
- Verify the current published versions on crates.io (`cargo search` / `cargo info`) for: `nautilus-interactive-brokers`, `nautilus-live`, `nautilus-backtest`, `nautilus-risk`, `nautilus-execution`, `nautilus-portfolio`, `nautilus-trading`, `nautilus-data`, `nautilus-indicators`, `nautilus-databento`, `nautilus-trader`, `rig-core`, `rmcp`, `sqlx`, `rust_decimal`, `mimalloc`, `aws-lc-rs`, `tracing`, `opentelemetry`.
- Reference anchors as of December 2026 (confirm before pinning): `nautilus-interactive-brokers` was `0.66.0`, `nautilus-live`/`nautilus-risk` were `0.68.0`, `nautilus-indicators`/`nautilus-databento` were `0.69.0`, `rig-core` was `0.47.2` (note: no longer forces `serde_json` `preserve_order`/`float_roundtrip`—enable explicitly on `serde_json` if needed), and `rmcp` was `3.15.0` (must be `>= 1.4.0` to include the `RUSTSEC-2026-0189` DNS-rebinding Host allowlist fix).
- Pick ONE mutually compatible `nautilus-*` minor line so `cargo tree -d` shows ZERO duplicate `nautilus-core` or `nautilus-model` crates in the workspace. (If `nautilus-interactive-brokers` trails `nautilus-live`, align sibling crates to the compatible release series matching `nautilus-interactive-brokers`—and check out the matching git tag in `/nautilus_trader` for reference.)
- Enable `high-precision` uniformly across every `nautilus-*` crate that exposes it, and verify 128-bit precision with a unit test.
- Use `crates.io` exclusively (no git deps), enforce a 3-day publication cooldown policy in docs/CI, commit `Cargo.lock`, and keep `trader-strategy` free of direct `tokio`.

## Files to Create in This Initialization Run (Phase 0 Scope)

1. `AGENTS.md` — Encode all 9 mandatory operating rules:
   - LLMs strictly out of execution (no broker SDKs/keys/`nautilus-execution`/`nautilus-live` in `trader-agents` or `trader-mcp`).
   - No direct `tokio` or network I/O in `trader-strategy` or backtest replay paths.
   - Uniform `high-precision` + pinned crates.io versions + committed `Cargo.lock` (never `"2.0.0"`).
   - Server-side UTC nanosecond `as_of_ts_ns` enforcement on every PIT/memory read; historical `ResearchSignalV1` uses `ts_init = generated_ts_ns` (not `as_of_ts_ns`).
   - Untrusted external text fenced in `<untrusted_data>`; `PointerId` handles, Async `handleId`, `DebounceHook`, explicit terminal states, `max_tool_rounds = 6`, `>= 2` independent `source_classes` for catalyst signals.
   - Redis `MessageBus` envelope contract: `topic` (no `*` or `?`), `type`, `payload_kind: "typed"`, `encoding: "json"`, self-contained provenance, TTL, `HMAC-SHA256`, bounded `autotrim_mins` + `autotrim_maxlen`.
   - 2026 regulatory/market rules: FINRA Rule 4210 intraday margin excess (no hardcoded obsolete PDT/$25k), 23/5 limit-only overnight trading + 7:55–9:05 PM ET window + Form T/U exclusion + carried-over halt/SSR, IRS Form 1099-DA wallet-by-wallet basis.
   - Fail closed (`load_cache = true`, NEVER `flush_on_start = true`, `shutdown_on_error = true`), single `LiveNode` per process, `RetainUnresolved` reconciliation + `EXTERNAL` fallback, secrets injected at runtime (never baked into Docker images).
   - No `yfinance`, no git-sourced Rust crates, stop for explicit human sign-off at every Phase Checkpoint (0 through 6).
2. `MASTER_PLAN.md` — Full phased roadmap with milestones, deliverables, tests, and hard go/no-go checkpoints:
   - Phase 0 (Week 1): Pinned workspace, supply-chain CI, Postgres/Redis infra, IBKR venue freeze (note Dec 31, 2026 expiration of IRS Notice 2026-20 crypto relief if user touches crypto).
   - Phase 1 (Weeks 2–3): `trader-ingest`, `trader-pit-store`, `ParquetDataCatalog`, EDGAR/news sanitizer, 20-case PIT test suite (unpadded dates like `2024-7-5`, 8/9 PM ET rollovers, Form T/U, `>= 85%` token reduction).
   - Phase 2 (Weeks 4–5): Pure-Rust `BacktestNode`, `nautilus-indicators`, quant-only baseline strategy, liquidity consumption + L2/L3 queue tracking where available, 1×/2×/4× slippage/fee stress, byte-identical replay check.
   - Phase 3 (Week 6): `trader-risk` (Rule 4210 + 23/5 + `proptest` invariants), `agentic-kill` CLI, `trader-ledger` (audit + Form 1099-DA tax lots), `CacheConfig` restore verification.
   - Phase 4 (Weeks 7–9): `trader-mcp` (`rmcp`), `trader-agents` (`rig-core` DAG, triage gate, 1-round debate, skills, corroboration, Ollama CI support), offline cassette replay, 50-case prompt-injection red-team suite, `<= 8` calls & `<= 30k` tokens/analyzed ticker target.
   - Phase 5 (Weeks 10–13): Redis Streams bridge, A/B fusion harness (Quant-only vs. LLM-veto vs. Combined tilt), 4-week (20 trading day) shadow/paper run on IBKR paper (`127.0.0.1:4002`), chaos drills (−10%/60s crash, stale feed, Redis outage, dropped ack, external manual order, 8–9 PM ET rollover), human review of `>= 30` transcripts. Hard gate: zero unexplained reconciliation drifts AND LLM variant beats Quant-only net of slippage, fees, and token cost.
   - Phase 6 (Weeks 14–19+): Isolated systemd/Docker deploy, canary live (`<= 10%` risk budget, single venue), 30 clean live trading days matching shadow slippage before scaling (10% → 25% → 50% → 100%).
3. `rust-toolchain.toml`, `Cargo.toml`, `Cargo.lock` (workspace root + all 9 crate manifests + stub `lib.rs`/`main.rs` files so `cargo check --workspace` passes).
4. `deny.toml` (LGPL-3.0-only allowlist matching NautilusTrader crates, ban duplicate/git deps), `.gitignore` (ignore `.env`, secrets, local DB/catalog data, `target/`), `.env.example` (clearly separating Plane B research keys vs. Plane A IBKR vars—commented placeholders only, zero real secrets).
5. `config/risk.toml` (conservative owner-set defaults: 5% RTH / 2% overnight max single position, 100% cash / `<= 150%` margin gross cap, $2,000 leverage floor, 1.5% daily loss / 6% peak-to-trough drawdown, 15 bps & 2s RTH / 40 bps & 10s overnight, limit-only overnight + 7:55–9:05 PM ET block, 1,800s intraday / 86,400s swing signal TTL, `min_corroboration = 2`, `daily_llm_spend_cap_usd`, `max_orders_per_min = 10`, `legacy_pdt_guard_enabled = false` toggle).
6. `config/ibkr.example.toml` (Gateway `127.0.0.1:4002` paper default, Paper TWS `7497`, Live TWS `7496`, unique `client_id` per process, matching instrument-provider config for data & execution, `RetainUnresolved` reconciliation, `EXTERNAL` fallback, `avg_px_open_reconciliation`, rate-limited single-order query settings, optional Databento data-only pairing & `futures_year_digits` note).
7. `docker-compose.yml` (PostgreSQL with volume + healthcheck, Redis with AOF enabled + healthcheck, OpenTelemetry collector config; optional commented-out IB Gateway profile—do NOT auto-start live trading).
8. `.github/workflows/ci.yml` (gates for `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo nextest`, `cargo deny`, `cargo vet`, `gitleaks`, `zizmor`, `osv-scanner`, and a script/step rejecting direct `tokio` inside `crates/trader-strategy/Cargo.toml` and `crates/trader-domain/Cargo.toml`, plus rejecting `nautilus-execution`/`nautilus-live` inside `trader-agents` and `trader-mcp`).
9. `migrations/0001_init.sql` (initial draft Postgres tables for `pit_documents`, `pit_pointers`, `analyst_memos`, `research_signals`, `decision_outcomes`, `execution_audit`, `tax_lots` with UTC timestamps and `as_of` indexes).
10. `crates/trader-domain/src/lib.rs` defining initial `ResearchSignalV1`, `RunSettings`, `TerminalState`, `ActionBias`, `SignalEnvelope` trait, and `PointerId` with `serde` derives and unit tests validating JSON schema round-trip and envelope rules (`topic` rejects `*`/`?`).
11. `skills/README.md` documenting how SHA-hashed Markdown research skill files will be stored and loaded in Phase 4.

## Verification Before Finishing Phase 0

Run and report the exact output of:
- `cargo tree -d` (confirming zero duplicate `nautilus-core` / `nautilus-model` versions)
- `cargo fmt --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo nextest run` (or `cargo test --workspace` if `cargo-nextest` isn't installed yet—note which tools are missing)
- Precision unit test confirming 128-bit high-precision mode is active across Nautilus types
- `ResearchSignalV1` / `topic` validation unit test
- `docker compose config` (syntax validation; only bring services up if Docker is running)

Do NOT implement Phase 1–6 business logic yet. When Checkpoint 0 checks pass (or if any toolchain/crate version conflict needs my decision), summarize what was created, show any warnings/missing CLI tools (`cargo-nextest`, `cargo-deny`, `cargo-vet`, `gitleaks`, `zizmor`, `osv-scanner`), and **STOP for my explicit sign-off before starting Phase 1**.