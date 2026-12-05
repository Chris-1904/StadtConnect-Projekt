#!/bin/sh
set -eu

case "${1:-}" in
    integration|e2e) suite=$1 ;;
    *) printf 'Aufruf: %s integration|e2e\n' "$0" >&2; exit 2 ;;
esac

cd "$(dirname "$0")/.."
docker info --format '{{.ServerVersion}}' >/dev/null
random_key() {
    python3 -c 'from secrets import token_hex; print(token_hex(32))'
}

POSTGRES_PASSWORD=$(random_key)
STADTCONNECT_MIGRATOR_PASSWORD=$(random_key)
STADTCONNECT_APP_PASSWORD=$(random_key)
STADTCONNECT_RATE_LIMIT_KEY=$(random_key)
STADTCONNECT_PROXY_KEY=$(random_key)
export POSTGRES_PASSWORD STADTCONNECT_MIGRATOR_PASSWORD STADTCONNECT_APP_PASSWORD
export STADTCONNECT_RATE_LIMIT_KEY STADTCONNECT_PROXY_KEY
export STADTCONNECT_ORIGIN=http://127.0.0.1:8000 STADTCONNECT_AUTH_MODE=closed-development
export STADTCONNECT_UNIVERSITY_DOMAINS=stud.th-mannheim.de,stud.hs-mannheim.de
export STADTCONNECT_REGISTER_CLIENTS_PER_HOUR=5 STADTCONNECT_REGISTER_EMAILS_PER_HOUR=3
export STADTCONNECT_REGISTER_GLOBAL_PER_MINUTE=30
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
    # Ein fehlgeschlagener Init-Dienst muss die Freigabe des Backends blockieren.
    if compose "$@" -f - up -d --build --wait <<'YAML'
services:
  migrate:
    environment:
      PGUSER: stadtconnect_app
YAML
    then
        printf '%s\n' 'Ein absichtlich fehlerhafter Migrationsdienst wurde akzeptiert' >&2
        exit 1
    fi
    if [ -n "$(compose "$@" ps --status running -q backend)" ]; then
        printf '%s\n' 'Das Backend läuft trotz fehlerhafter Migration' >&2
        exit 1
    fi
    compose "$@" up -d --wait
    address=$(compose "$@" port frontend 8080)
    # Der Browser sendet bei POST die echte Origin einschließlich des dynamischen Ports.
    export STADTCONNECT_ORIGIN="http://$address"
    compose "$@" up -d --wait --no-deps backend
    npm --prefix StadtConnect run test:compose -- "http://$address"
    python3 scripts/test-observability.py "http://$address" \
        docker compose --env-file /dev/null --project-name "$project" "$@"
    compose "$@" up -d --wait --scale backend=2
    # Browser- und Proxy-Nachweise beginnen jeweils mit frischen Quoten.
    compose "$@" exec -T postgres sh -c 'PGPASSWORD="$POSTGRES_PASSWORD" psql --no-password -h postgres -U "$POSTGRES_USER" -d "$POSTGRES_DB" -v ON_ERROR_STOP=1 -c "DELETE FROM rate_limit_buckets"' >/dev/null
    python3 scripts/test-registration.py "http://$address" \
        docker compose --env-file /dev/null --project-name "$project" "$@"
fi
