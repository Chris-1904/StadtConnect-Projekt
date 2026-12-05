#!/bin/sh
set -eu

case "${1:-}" in
    integration|e2e) suite=$1 ;;
    *) printf 'Aufruf: %s integration|e2e\n' "$0" >&2; exit 2 ;;
esac

cd "$(dirname "$0")/.."
docker info --format '{{.ServerVersion}}' >/dev/null
POSTGRES_PASSWORD=$(python3 -c 'from secrets import token_hex; print(token_hex(24))')
export POSTGRES_PASSWORD
export POSTGRES_USER=stadtconnect POSTGRES_DB=stadtconnect
export POSTGRES_TEST_PORT=0 STADTCONNECT_FRONTEND_PORT=0

suffix=$(python3 -c 'from secrets import token_hex; print(token_hex(8))')
project=stadtconnect-$suite-$suffix
set -- -f compose.yaml -f scripts/compose.ephemeral.yaml
if [ "$suite" = integration ]; then
    set -- "$@" -f compose.test.yaml
fi

compose() {
    docker compose --env-file /dev/null --project-name "$project" "$@"
}

cleanup() {
    result=$?
    trap - 0
    if [ "$result" -ne 0 ]; then
        compose "$@" ps -a >&2 || :
        compose "$@" logs --tail 50 >&2 || :
    fi
    if ! compose "$@" down --rmi local; then
        [ "$result" -ne 0 ] || result=1
    fi
    exit "$result"
}

trap 'cleanup "$@"' 0
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP

if [ "$suite" = integration ]; then
    compose "$@" up -d --build --wait postgres
    address=$(compose "$@" port postgres 5432)
    STADTCONNECT_TEST_DATABASE_URL="postgres://$POSTGRES_USER:$POSTGRES_PASSWORD@$address/$POSTGRES_DB?sslmode=disable" \
        cargo test --locked --manifest-path src/backend/Cargo.toml -p stadtconnect-adapters \
        postgres_migration_seed_and_places_api -- --ignored
else
    export STADTCONNECT_CARTO_BROWSER_KEY=synthetic-browser-key
    compose "$@" up -d --build --wait
    address=$(compose "$@" port frontend 8080)
    npm --prefix StadtConnect run test:compose -- "http://$address"
    python3 scripts/test-observability.py "http://$address" \
        docker compose --env-file /dev/null --project-name "$project" "$@"
fi
