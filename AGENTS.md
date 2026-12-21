# centaRadar operating rules

Use [init_prompt.md](./init_prompt.md) for initialization scope and
[blueprint.md](./blueprint.md) for phase deliverables. The initial venue is
IBKR paper US equities. See [README.md](./README.md) for setup and check commands.

1. Keep LLMs out of execution. Plane A owns strategy and risk; Plane B owns
   ingest, storage, MCP, and bounded research. Separate OS processes and privileges.
   Never give Plane B broker keys, broker SDKs, `nautilus-execution`,
   `nautilus-live`, or an execution-state write path.
   `trader-domain` and `trader-ledger` are shared; only live loads IBKR credentials.
2. No direct Tokio, network I/O, or LLM calls in strategy or synchronous replay.
   Keep research dependencies out of the backtest and execution binaries.
3. Use exact crates.io pins and version the lockfile. No git dependencies,
   Nautilus `2.0.0` crate versions, or releases younger than three days. Keep
   one Nautilus core/model version and enable `high-precision` on each crate that
   exposes it. Verify 128-bit price and quantity with the precision test.
4. Enforce UTC nanosecond `as_of_ts_ns` server-side on every PIT and memory
   read. Historical signal `ts_init` is `generated_ts_ns`, not `as_of_ts_ns`.
5. Fence external text in `<untrusted_data>`. Use `PointerId` and async
   `handleId`, `DebounceHook`, and explicit terminal states (`SUCCESS`,
   `NOT_YET_PUBLISHED`, `NO_DATA_AVAILABLE`, `FAILED`). Cap tool rounds at six,
   debate at one round, and risk rounds at zero. Verify citations and at least
   two independent source classes for catalyst signals in Rust.
6. External Redis MessageBus entries require a non-wildcard `topic`, `type`,
   `payload_kind: "typed"`, `encoding: "json"`, self-contained provenance, TTL,
   and HMAC-SHA256. Bound streams by both `autotrim_mins` and `autotrim_maxlen`.
7. Keep owner-controlled Rule 4210 intraday margin excess and the configurable
   legacy PDT transition guard; do not hardcode a $25k rule. Preserve 23/5
   limit-only overnight, the 7:55–9:05 PM ET block, Form T/U exclusion from RTH
   OHLC, carried-over halt/SSR, and wallet-by-wallet Form 1099-DA cost basis.
8. Fail closed: `load_cache = true`, never `flush_on_start = true`,
   `shutdown_on_error = true`, one LiveNode per process, `RetainUnresolved`
   and `EXTERNAL` fallback. Inject process-specific secrets at runtime; never
   bake them into images.
9. No `yfinance` or upstream runtime copying. Stop at every checkpoint
   (0–6) for explicit owner sign-off, even when tests pass.

Run the README checks and `cargo deny --locked check`, `cargo vet --locked`,
`gitleaks git --redact .`, `zizmor --strict-collection --pedantic .github/workflows`,
and `osv-scanner scan source --lockfile Cargo.lock` before checkpoint review.
