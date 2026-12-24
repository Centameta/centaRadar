#!/bin/sh
set -eu

case "$#:${1-}" in
    0:) integration_only=0 ;;
    1:--integration-only) integration_only=1 ;;
    *)
        printf 'Usage: sh scripts/dev-smoke.sh [--integration-only]\n' >&2
        exit 2
        ;;
esac

fixture_path() {
    if [ "$1" != x ]; then
        printf '/dev/null\n'
        return
    fi
    if [ ! -f "$2" ] || [ ! -r "$2" ]; then
        printf '%s must be a readable regular file\n' "$3" >&2
        exit 1
    fi
    case "$2" in
        /*) printf '%s\n' "$2" ;;
        *) printf '%s/%s\n' "$PWD" "$2" ;;
    esac
}

finnhub_path=$(fixture_path "${FINNHUB_FIXTURE_PATH+x}" "${FINNHUB_FIXTURE_PATH-}" FINNHUB_FIXTURE_PATH)
edgar_path=$(fixture_path "${EDGAR_SNAPSHOT_PATH+x}" "${EDGAR_SNAPSHOT_PATH-}" EDGAR_SNAPSHOT_PATH)
finnhub_stdin=0
edgar_stdin=0
if [ "$finnhub_path" != /dev/null ]; then finnhub_stdin=1; fi
if [ "$edgar_path" != /dev/null ]; then edgar_stdin=1; fi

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
if [ "$integration_only" -eq 0 ]; then
    dev_compose exec -T dev sh -ec '
        cargo check --workspace --locked --quiet
        cargo fmt --check
        cargo clippy --workspace --all-targets --locked --quiet -- -D warnings
        cargo test --workspace --locked --quiet
        python3 scripts/check-dependencies.py
    '
fi
dev_compose exec -T -e PGPASSWORD -e PGHOST=postgres -e PGUSER=centaradar -e PGDATABASE=centaradar \
    -e "EDGAR_SNAPSHOT_STDIN=$edgar_stdin" dev \
    cargo test --locked -p trader-ingest --test edgar_postgres -- --ignored \
    < "$edgar_path"
dev_compose exec -T -e PGPASSWORD -e PGHOST=postgres -e PGUSER=centaradar -e PGDATABASE=centaradar \
    -e "FINNHUB_FIXTURE_STDIN=$finnhub_stdin" dev \
    cargo test --locked -p trader-ingest --test finnhub_postgres -- --ignored --nocapture \
    < "$finnhub_path"
