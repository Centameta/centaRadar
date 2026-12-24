# centaRadar

Pure-Rust trading research scaffold. Initial venue: US equities on Interactive
Brokers paper. Phase 0 binaries do not connect to brokers, place orders, or call
models.

## Prerequisites and checks

Install `rustup`, Python 3.11+, and Docker with Compose. Rust 1.100.1, rustfmt,
and Clippy are pinned in `rust-toolchain.toml`. CI also uses cargo-nextest,
cargo-deny, cargo-vet, gitleaks, zizmor, and osv-scanner.

```sh
cargo check --workspace --locked
cargo fmt --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo nextest run --workspace --locked
python3 scripts/check-dependencies.py
docker compose config --quiet
```

Without nextest, use `cargo test --workspace --locked`. For a local Compose
smoke test, supply your own `POSTGRES_PASSWORD` via the environment or an ignored
`.env`, then run `docker compose up --wait` and `docker compose down` when done.
No ports are published to the host. Compose does not apply the draft migration.

Cargo Vet starts with exact-version exemptions for this baseline. They are
not audit certifications; review new and updated dependencies before approval.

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
does not determine availability. The Rust contract is in place; PostgreSQL
queries must enforce it server-side for both documents and their pointers.
