#!/bin/sh
set -eu

cd "$(dirname "$0")/.."

DEV_UID=${DEV_UID:-$(id -u)}
DEV_GID=${DEV_GID:-$(id -g)}
if [ "$DEV_UID" -eq 0 ]; then DEV_UID=1000; fi
if [ "$DEV_GID" -eq 0 ]; then DEV_GID=1000; fi
POSTGRES_PASSWORD=$(openssl rand -hex 24)
PGPASSWORD=$POSTGRES_PASSWORD
project="centaradar-smoke-$(openssl rand -hex 8)"
export DEV_UID DEV_GID POSTGRES_PASSWORD PGPASSWORD

dev_compose() {
    docker compose -p "$project" -f docker-compose.yml -f docker-compose.dev.yml --profile dev "$@"
}

cleanup() {
    result=$?
    trap - EXIT
    if ! dev_compose down --volumes --rmi local; then
        printf 'Could not clean up Compose project %s\n' "$project" >&2
        exit 1
    fi
    exit "$result"
}

dev_compose config --quiet
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

dev_compose build dev
dev_compose up --no-build --wait --wait-timeout 120
dev_compose exec -T dev sh -ec '
    test "$(id -u)" -eq "$1"
    test "$(id -g)" -eq "$2"
    test -w "$CARGO_HOME"
    test -w "$CARGO_TARGET_DIR"
' sh "$DEV_UID" "$DEV_GID"
dev_compose exec -T dev pg_isready -h postgres -U centaradar -d centaradar
dev_compose exec -T redis redis-cli ping
dev_compose exec -T -e PGPASSWORD dev \
    psql -X -h postgres -U centaradar -d centaradar -v ON_ERROR_STOP=1 \
    -f migrations/0001_init.sql -f migrations/0002_pit_storage.sql \
    -f tests/pit_postgres.sql
dev_compose exec -T dev bash -ec '
    cargo check --workspace --locked --quiet
    cargo fmt --check
    cargo clippy --workspace --all-targets --locked --quiet -- -D warnings
    cargo test --workspace --locked --quiet
    python3 scripts/check-dependencies.py
'
dev_compose exec -T -e PGPASSWORD -e PGHOST=postgres -e PGUSER=centaradar -e PGDATABASE=centaradar dev \
    cargo test --locked -p trader-ingest --test edgar_postgres -- --ignored
