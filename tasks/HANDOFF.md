# centaRadar agent handoff

## Mission

Set up a reproducible **development and test container**, verify the existing
baseline, then continue Phase 1. This is not a production deployment. Do not
start IB Gateway, enable order routing, or introduce model calls.

Read [AGENTS.md](../AGENTS.md), [README.md](../README.md),
[init_prompt.md](../init_prompt.md), and the [Phase 1 blueprint](../blueprint.md#phase-1-point-in-time-data-foundation-and-ingestion-weeks-23)
before editing. [MASTER_PLAN.md](../MASTER_PLAN.md) summarizes checkpoint gates.
[Task 1](./task1.md) was scaffold-only; this handoff continues the approved work.

## Starting point

- Repository: <https://github.com/Centameta/centaRadar>. Clone it if absent.
  In an existing clone, inspect `git status --short --branch` before updating;
  use `git pull --ff-only origin main` from a clean `main`. Preserve newer work.
- Known baseline: `cd8fc0b` on `main`. Checkpoint 0 received owner approval.
  The Phase 0 scaffold's [hosted checks passed](https://github.com/Centameta/centaRadar/actions/runs/50795550109).
- Phase 1 has one completed slice: the [Rust PIT contract](../crates/trader-pit-store/src/lib.rs)
  makes documents visible only when publication/acceptance **and** ingestion
  are at or before an inclusive UTC Unix-nanosecond cutoff. Reporting-period
  end is descriptive. Six offline boundary cases passed. No database read
  path enforces this yet.
- [Compose](../docker-compose.yml) already defines PostgreSQL, Redis with AOF,
  and an OpenTelemetry collector. It publishes no host ports and does not
  apply the [draft SQL migration](../migrations/0001_init.sql). No project
  Dockerfile or devcontainer exists at the known baseline. The four application
  binaries are inactive stubs, not services to start.

## 1. Set up and verify the dev container

1. Check Docker and Compose availability. Use the host's native architecture
   without forcing a platform. Report missing
   prerequisites instead of installing host software without owner approval.
2. Reuse existing infrastructure Compose services. Add a minimal, opt-in
   development container definition as needed for Rust and integration tests.
   Match [the pinned toolchain](../rust-toolchain.toml): Rust `1.100.1`, Clippy,
   and rustfmt; include Python 3.11+ for the existing dependency check. Use a
   non-root developer user and keep build caches separate from tracked source.
   Keep credentials and local data out of the image and build context. Do not
   mount the host Docker socket, use privileged mode, or publish ports by default.
3. Use a dedicated test Compose project name so its services and volumes cannot
   be confused with saved data. Supply a disposable `POSTGRES_PASSWORD` through
   the runtime environment or an ignored env file; never print or commit it.
   From the dev container, use Compose DNS (`postgres`, `redis`), not
   `localhost`. Any test connection should point only at this disposable stack.
4. Validate Compose with `docker compose config --quiet`, build the dev image,
   and run `docker compose up --wait` using the dedicated project. Verify
   PostgreSQL with `pg_isready` and Redis with `redis-cli ping`. Apply the draft
   migration explicitly with `psql -v ON_ERROR_STOP=1` to an empty test database;
   verify it succeeds. Run the following in the dev container:

   ```sh
   cargo check --workspace --locked
   cargo fmt --check
   cargo clippy --workspace --all-targets --locked -- -D warnings
   cargo test --workspace --locked
   python3 scripts/check-dependencies.py
   ```

   Document exact build, run, test, and stop commands for the setup you
   actually implement. Stop the test stack after verification. Remove only
   volumes you created and explicitly designated as disposable.

## 2. Continue Phase 1 in order

### Progress on `copilot/portable-dev-setup`

- The owner ran `sh scripts/dev-smoke.sh` at `62b5803`: all four services
  became healthy, both migrations applied, all 25 PostgreSQL PIT cases passed
  with zero post-cutoff leaks, all 15 Rust tests passed, and the disposable
  stack was removed. CI now runs one ARM64 container integration job and a
  separate Rust workspace job, on pull requests and pushes to `main`.
- Offline normalization and the synthetic Nautilus Parquet round-trip pass,
  including Form T/U exclusion from regular-session OHLC. The synthetic
  news benchmark reduced `cl100k_base` tokens from 1,364 to 71 (94.79%).
  The [government-release benchmark](../README.md) measured
  37,126 raw to 2,374 clean tokens (93.61%) across Federal Reserve and FDIC
  release pages. Neither benchmark measures provider-specific token reduction.
- The offline Finnhub Company News decoder normalized all 250 records in an
  authorized AAPL response. It preserves each raw JSON object and separates
  publication and ingestion clocks. The disposable PostgreSQL smoke test
  checked all 250 documents and pointers immediately before and at the
  ingestion cutoff, compared original bytes and cleaned text, and rolled back.
  No provider data or credentials are committed. Confirm Finnhub retention
  rights before enabling persistent production ingestion. Real Tiingo archival
  remains unverified: [Tiingo section 1.6](https://www.tiingo.com/tos/) prohibits
  durable storage of both raw and derived data on Starter and trial plans.
  Synthetic Tiingo coverage validates backfilled publication and crawler
  clocks separately from local receipt. No Tiingo data was downloaded.
- The offline SEC submissions decoder joins clocks by accession, retains
  nanosecond acceptance precision, and rejects missing or ambiguous source
  clocks. The Docker smoke test archives a synthetic submission's original
  bytes and decoded clocks in PostgreSQL, then verifies document and pointer
  visibility at the exact ingestion cutoff. The same test also passed with a
  [pinned public SEC snapshot](https://raw.githubusercontent.com/dgunning/edgartools/d5e8247bec90ad1e4baf935a2ba42bda218386ac/data/company_submission.json)
  mirrored by EdgarTools (1,001 entries). It archived the original JSON for
  accession `0001790565-22-000015` with the independently verified report
  date `2022-11-28` and acceptance clock `2022-11-30T16:42:36Z`. The disposable
  stack was removed. Live SEC retrieval with the operator's contact remains
  unverified.
- The [free AAPL trade sample](https://stockdataarchive.com/free-intraday-data/)
  was inspected locally (754,422 rows) without retaining or redistributing it.
  It has separate integer nanosecond event/SIP clocks, decimal prices and sizes,
  numeric sale conditions, and corrections. Do not import for RTH OHLC until
  the publisher's condition mapping and correction semantics are verified.
  [Alpaca Basic](https://docs.alpaca.markets/us/docs/about-market-data-api) is
  another free candidate with an account, but IEX-only real-time coverage
  cannot stand in for consolidated SIP/TRF or overnight coverage.
- The [official NYSE Daily TAQ sample](https://ftp.nyse.com/Historical%20Data%20Samples/DAILY%20TAQ/)
  provides documented conditions and corrections without an account. The
  `nyse_taq` example imported 45,496 AA trades into Nautilus-format Parquet.
  An independent Arrow read verified both UTC nanosecond clocks, exact
  prices and sizes, and no T/U or nonzero correction records. The official
  Nautilus 0.70.0 `ParquetDataCatalog` also discovered the file by instrument
  and returned all 45,496 trades in matching order with exact typed fields.
  The verifier ran outside the workspace; no persistence dependency or
  provider data was added.
- Checkpoint 1 is open. The [original hosted supply-chain job](https://github.com/Centameta/centaRadar/actions/runs/51548261306/job/159313663093)
  failed Cargo Deny's duplicate-version ban. The lockfile now resolves `ahash`
  to the already-locked `getrandom` 0.4.4 across targets; Cargo Deny 0.22.3
  passes locally and in [hosted CI](https://github.com/Centameta/centaRadar/actions/runs/51552149320/job/159326705977)
  without a policy exception. Imports from the
  [Cargo Vet registry](https://mozilla.github.io/cargo-vet/importing-audits.html#the-registry)
  reduced the Cargo Vet 0.10.5 gap from 196 to 166 dependencies without
  `safe-to-deploy` evidence. Mozilla's base review and Ariel OS's delta cover
  `num-complex` 0.4.6. Published
  [Open Device Partnership audits](https://github.com/OpenDevicePartnership/rust-crate-audits)
  and chains from existing sources dropped the count to 158. Exact-version
  automated source reviews for `scopeguard` 1.2.0, `cfg-if` 1.0.5, and
  `equivalent` 1.0.3 reduced it to 155. A published audit chain from Mozilla,
  Bytecode Alliance, and Open Device Partnership covers `hashbrown` 0.14.5,
  leaving 154. The evidence is locked; ten obsolete exemptions were removed
  and none were added or expanded.
  The owner temporarily deferred Cargo Vet as a CI blocker. CI still runs it
  and reports failures. Restore enforcement once locked vetting passes; this
  deferral does not sign off on Checkpoint 1.
  OSV Scanner 2.8.0 reports the `chrono` 0.4.46
  maintenance advisory (`RUSTSEC-2026-0543`) with no fixed version.
  The owner approved a [single OSV exception](../osv-scanner.toml) expiring
  on 2027-02-22. The scan passes with it and fails on the same advisory
  when the expiry is in the past. This does not change Cargo Vet policy.
  Arrow 60.2.0 and Nautilus serialization 0.70.0 were still the latest
  published releases at verification. Arrow 60.3.0-rc1 and upstream `main`
  still require Chrono. The experimental Jiff feature replaces timezone
  lookup, not the Chrono dependency. Polars' Arrow crate also requires Chrono;
  swapping in its Parquet writer does not remove the advisory.
  Triage the current audit gaps by comparing the locked Cargo Vet output
  with `cargo tree --locked --workspace --target all` for normal edges
  (excluding proc macros), then normal/build edges. Of the 154 missing
  versions, 105 occur in the normal graph, 34 more occur on build or
  proc-macro paths, and 15 are outside those Cargo tree views. Review the
  direct ingest and catalog roots first: HTML parsing, time/JSON decoding,
  Nautilus model/serialization, and Parquet. This classification sets review
  order only; it does not lower vetting criteria for any dependency.
  Verify provider integration using authorized fixtures, rerun the full
  checkpoint checks, and obtain explicit owner approval before Phase 2.

- [x] **PostgreSQL and raw storage.** Persist immutable raw bytes and metadata.
  Require a bound `as_of_ts_ns` in document and pointer reads. Join pointers
  to their parent document and enforce both availability clocks in SQL, before
  returning any rows. Use offline PostgreSQL fixtures for exact-cutoff,
  late-publication, late-ingestion, and strict date normalization (including
  an unpadded date such as `2024-7-5`). Compare timestamps numerically, not as
  text. Add a new migration if the persisted schema needs to change.
- [ ] **Feed normalization.** Add the requested `FeedNormalizer` boundary,
  EDGAR rate limiting (8 requests/sec) and truthful User-Agent, XBRL aliases
  with original filing context, and news sanitation with retained raw inputs
  and content-addressed pointers. Test offline first. Follow the blueprint
  for Finnhub and Tiingo; obtain approval before using credentials or paid feeds.
- [x] **Market catalog.** Import licensed fixtures into Nautilus-compatible
  Arrow/Parquet with UTC nanosecond timestamps. Verify overnight session
  rollovers, Form T/U exclusion from RTH OHLC, and market-state flags. Keep the
  fixture path offline and request licensed inputs if none are available.
- [ ] **Checkpoint 1.** Run at least 20 PIT integration cases. Verify zero
  post-cutoff leaks and zero Form T/U contamination in RTH OHLC. Measure at
  least 85% news token reduction on representative fixtures, reporting the
  tokenizer and raw/clean totals. Run the full checks in [AGENTS.md](../AGENTS.md).
  Report results and stop for explicit owner approval before Phase 2.

## Guardrails and reporting

Keep Plane A execution and Plane B research in separate processes with
separate privileges. Plane B gets no broker credentials or execution-state
write path. TradingAgents is a Phase 4 design reference only; do not install
or port its runtime. Pin new crates exactly from crates.io, enforce the
three-day cooldown, update `Cargo.lock`, and keep one Nautilus core/model
version. Do not add trading, model, or production services to this dev setup.

On handback, list files changed, commands run and results, any host installs
or resources left running, and the next unchecked task. Do not push without
owner authorization.
