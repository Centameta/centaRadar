# centaRadar

Pure-Rust trading research scaffold. Initial venue: US equities on Interactive
Brokers paper. Phase 0 binaries do not connect to brokers, place orders, or call
models.

## Prerequisites and checks

Install `rustup`, Python 3.11+, and Docker with Compose. Rust 1.100.1, rustfmt,
and Clippy are pinned in `rust-toolchain.toml`. CI also uses
cargo-deny, cargo-vet, gitleaks, zizmor, and osv-scanner.

```sh
cargo check --workspace --locked
cargo fmt --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python3 scripts/check-dependencies.py
```

For a local Compose smoke test, supply your own `POSTGRES_PASSWORD` via the
environment or an ignored `.env`, then run `docker compose up --wait` and
`docker compose down` when done.
No ports are published to the host. Compose does not apply the draft migration.

### Development and integration-test container

Use Docker Engine with Compose v2 or newer on Linux, or Docker Desktop in Linux
container mode (on Windows, use a checkout in the WSL Linux filesystem). The
images use the host's native architecture; do not force `--platform`.
The host needs Git and OpenSSL, but not Rust or Python. Use a checkout without
broker keys, feed credentials, or saved local data. No Docker socket or host
ports are exposed.

From the repository root, build and test in a disposable stack:

```sh
sh scripts/dev-smoke.sh
```

The script matches the host UID/GID (uses 1000 for root IDs), checks Compose,
builds the image, waits for PostgreSQL and Redis, applies migrations to a fresh
database, and runs PIT fixtures and locked Rust checks. It removes its uniquely
named containers, volumes, and dev image even if a check fails.
CI runs `sh scripts/dev-smoke.sh --integration-only`
on one ARM64 runner. This mode still validates Compose, starts the stack, and
runs the PostgreSQL and feed integration tests. The separate Rust job runs
formatting, lint, dependency boundaries, and workspace tests once.
CI runs on pull requests and pushes to `main`, not on every branch push.

For an interactive dev shell, use a separate Compose project. These commands
build for the current host IDs and keep the build cache in named volumes.
Use nonzero IDs, or omit both exports to use UID/GID 1000:

```sh
export DEV_UID="$(id -u)" DEV_GID="$(id -g)"
export POSTGRES_PASSWORD="$(openssl rand -hex 24)"
dev_compose() {
  docker compose -p centaradar-dev -f docker-compose.yml -f docker-compose.dev.yml --profile dev "$@"
}
dev_compose up --build --wait
dev_compose exec dev bash
dev_compose down
unset DEV_UID DEV_GID POSTGRES_PASSWORD
```

Rebuild on each device; do not copy Cargo cache volumes between architectures
or users. For a different UID/GID on the same host, start a new Compose project
so cache volumes have the right ownership. Apply migrations explicitly; only
use `down --volumes` to delete a project's disposable data. This setup is for
development and tests, not production or live trading.

Cargo Vet starts with exact-version exemptions for this baseline. They are
not audit certifications; review new and updated dependencies before approval.
CI runs the supply-chain checks independently so one failure does not hide
another result. Cargo Vet temporarily reports findings without failing CI;
all other checks remain blocking. Restore Cargo Vet enforcement when the
locked dependency versions pass vetting.
Tool versions are pinned in the [CI workflow](./.github/workflows/ci.yml).
GitHub Actions caches the installed executables, not scan results, advisory
data, credentials, or feed fixtures. A cache miss rebuilds the pinned tools;
checks still run on every workflow run.

## Layout

- `trader-strategy` and `trader-risk`: deterministic execution plane.
- `trader-ingest`, `trader-pit-store`, `trader-mcp`, and `trader-agents`:
  isolated research plane.
- `trader-domain` and `trader-ledger`: shared boundaries.
- `trader-app`: four inactive binary entry points.
- [config](./config), [migrations](./migrations), and [skills](./skills): draft
  infrastructure and future research conventions.

See [AGENTS.md](./AGENTS.md) for operating rules and [blueprint.md](./blueprint.md)
for the phased plan. Stop at each checkpoint for owner sign-off.

Phase 1 point-in-time reads use an inclusive UTC Unix-nanosecond cutoff. A
document is visible only when both its source publication/acceptance time and
its local ingestion time are at or before `as_of_ts_ns`. The reporting period
does not determine availability. PostgreSQL enforces this for `pit_document_at`
and `pit_pointer_at`; pass the ID and cutoff as bound parameters. Use
`pit_utc_date_start_ns` to normalize a date such as `2024-7-5` to UTC midnight,
not end of day. `pit_archive_document` stores original bytes separately by
digest; `pit_archive_pointer` binds each cleaned extract to its parent document.
Grant read functions to a dedicated reader and archive functions to a dedicated
writer; grant neither role direct access to PIT tables or execution tables. The
Compose database owner is for disposable tests only, not a Plane B service login.
The PIT migration targets the empty Phase 0 draft; any existing document rows
require an explicit raw-blob backfill before applying it.

The offline feed normalizers retain the original bytes and three PIT clocks.
The XBRL normalizer groups known GAAP/IFRS tags without dropping their filing
context; the news normalizer extracts plain text, not trusted HTML. It does not
execute scripts or evaluate external CSS. Live REST/WS adapters are not wired.
Use one shared rate bucket per provider, including retries, and supply actual
operator contact information for the EDGAR User-Agent before enabling requests.
For a locally saved [SEC submissions response](https://www.sec.gov/search-filings/edgar-application-programming-interfaces),
`edgar_filing_timestamps` matches the accession in `filings.recent` and
converts `acceptanceDateTime` to UTC nanoseconds. It uses `reportDate` only
as the reporting period and takes the local archival time separately. Missing
or ambiguous accessions, missing report dates, and invalid clocks fail instead
of falling back to `filingDate`. This decoder does not fetch files, follow
historical submissions links, or write to the archive.
The [Docker smoke test](./scripts/dev-smoke.sh) also passes decoded fixture
clocks and original bytes to PostgreSQL. It streams a payload larger than
common per-argument limits through `psql` stdin, verifies document and pointer
visibility at the exact ingestion cutoff, and rolls the fixture back.
To repeat the check with the
[pinned public SEC snapshot mirrored by EdgarTools](https://raw.githubusercontent.com/dgunning/edgartools/d5e8247bec90ad1e4baf935a2ba42bda218386ac/data/company_submission.json),
save that file outside Git and set `EDGAR_SNAPSHOT_PATH` to its path when
running `sh scripts/dev-smoke.sh`. This mode checks accession
`0001790565-22-000015` against its independently verified UTC report-date
and acceptance clocks. It does not call EDGAR or test live retrieval.

To measure news cleanup, install `tiktoken==0.12.0` in a disposable Python
environment and run:

```sh
cargo build --locked -p trader-ingest --example news_extract
python3 scripts/measure-news-tokens.py --extractor \
  "${CARGO_TARGET_DIR:-target}/debug/examples/news_extract" tests/fixtures/news/*.html
```

The script reports `cl100k_base` token totals and fails below 85% reduction.
The checked-in synthetic layouts smoke-test the measurement. The same command
accepts local UTF-8 copies of authorized releases. On 2026-12-24, the
[Federal Reserve FOMC statement](https://www.federalreserve.gov/newsevents/pressreleases/monetary20240918a.htm)
measured 16,643 raw / 515 clean tokens and the
[FDIC quarterly banking release](https://www.fdic.gov/news/press-releases/2025/fdic-insured-institutions-reported-return-assets-111-percent-and-net)
measured 20,483 raw / 1,859 clean tokens. Combined: 37,126 raw / 2,374 clean,
93.61% reduction with `tiktoken==0.12.0`. Spot checks confirmed the Fed rate
decision and FDIC net-income figures survived extraction. Live page templates
can change these counts. This validates government-release HTML, not
Finnhub or Tiingo payloads.

To normalize a saved, authorized [Finnhub Company News response](https://finnhub.io/docs/api/company-news)
offline, run:

```sh
cargo run --locked -p trader-ingest --example finnhub_company_news -- \
  "$(date -u +%s%N)" < "$HOME/.local/share/centaradar/fixtures/finnhub-company-news.json"
```

The command uses the current Unix nanosecond clock for this dry run. Archive
callers must pass the actual local ingestion clock. Finnhub `datetime` is
publication in Unix seconds; for news it also serves as the descriptive
event clock. The decoder preserves each original JSON object, cleans visible
headline and summary text, and rejects duplicate IDs and invalid clocks.
Provider metadata and cleaned text remain untrusted. The example prints only
the count, makes no network requests, and does not write to the PIT store.
It normalized all 250 records in an authorized AAPL response. Keep real
provider inputs outside Git. Tiingo response verification remains separate.

The Docker smoke test archives synthetic Finnhub news by default. To run
the same PostgreSQL assertions on a saved, authorized response:

```sh
FINNHUB_FIXTURE_PATH="$HOME/.local/share/centaradar/fixtures/finnhub-company-news.json" \
  sh scripts/dev-smoke.sh
```

The test streams the response into the disposable stack, checks every document
and pointer one nanosecond before and at the ingestion cutoff, compares the
original bytes and cleaned text, and rolls the archive transaction back.
This is a disposable verification run, not authorization for persistent
Finnhub ingestion. [Finnhub's terms](https://finnhub.io/terms-of-service)
restrict personal plans to personal use and require written approval for
redistribution. Confirm retention rights before enabling persistent ingestion.
[Tiingo's terms, section 1.6](https://www.tiingo.com/tos/), prohibit retaining
raw or derived data in durable storage on Starter or trial plans. Do not
save real Tiingo fixtures on those plans; use synthetic schema fixtures
unless a source with explicit archival rights is available.
The transient Tiingo clock decoder is tested only with synthetic items.
It preserves [Tiingo's separate publication and crawler times](https://www.tiingo.com/documentation/news)
and rejects a local receipt before either time. It does not fetch or archive
Tiingo content.

Offline market tags use the supplied venue calendar and New York civil time.
The 8 PM TRF and 9 PM SIP rollover tags are separate. Form T/U prints are
ineligible for regular-session OHLC, and market-state flags change only on
explicit feed updates. The trade writer uses the pinned Nautilus Arrow codec:
both `ts_event` and `ts_init` are `Timestamp(Nanosecond, UTC)` in Parquet.
Each file contains one instrument with consistent price and size precision and
ascending `ts_init`.

```sh
cargo test --locked -p trader-ingest --test offline_trade_parquet
```

This credential-free test filters synthetic trades, writes a Parquet file
payload, and reads it back through Nautilus's trade decoder. It verifies
nanosecond timestamps, price and size precision, and OHLC without Form T/U
prints. It does not import provider data or exercise `ParquetDataCatalog`
directory discovery. A separate local check with `nautilus-persistence` 0.70.0
discovered the same file in a temporary catalog and returned the same trades.
The persistence crate is not a workspace dependency: its test graph did not
pass Cargo Deny's duplicate-version and license checks. Arrow's dependency on
`chrono` is flagged as unmaintained by OSV; no patched version is listed in
[RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html).
The [OSV exception](./osv-scanner.toml) expires on 2027-02-22. Remove it
earlier if a compatible release drops Chrono. Other advisories and Cargo Vet
remain enforced.

For an offline check with real data, use the
[NYSE Daily TAQ sample](https://ftp.nyse.com/Historical%20Data%20Samples/DAILY%20TAQ/) and its
[trade file specification](https://www.nyse.com/publicdocs/nyse/data/Daily_TAQ_Client_Spec_v4.3.pdf).
The `nyse_taq` example takes the pipe-delimited header and complete trade
rows for a normal full trading day. Supply the date and instrument explicitly:

```sh
cargo run --locked -p trader-ingest --example nyse_taq -- \
  2026-07-01 AA.XNYS aa.parquet < local-nyse-trades.txt
```

The July 1 sample is over 4 GB compressed; a 16 MiB prefix sufficed for the
AA check. When preparing a prefix, decompress it locally and discard the final
partial line. Do not commit provider data. The example uses participant time
for `ts_event` and SIP publication for `ts_init`, requires both in RTH, and
keeps only plain, uncorrected prints. It is not a full TAQ bar builder: it
doesn't reconstruct corrections, include every OHLC-eligible condition, or
handle special-session calendars.

An independent Arrow read verified all 45,496 AA output rows against the
sample's exact IDs, prices, sizes, and UTC nanosecond clocks. No T/U or
nonzero correction records entered the output. A separate local check placed
the file in a temporary Nautilus 0.70.0 `ParquetDataCatalog` using its
instrument directory and `ts_init` range filename. A query by instrument
without an explicit file path discovered all 45,496 trades and matched
their order, IDs, instrument, side, raw prices and sizes, and both clocks.
This is an interoperability check, not approval of the persistence graph
for deployment.
