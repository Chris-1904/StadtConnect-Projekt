#!/bin/sh
set -eu

case "${1:-}" in
    integration|e2e|auth|meetups|frontend|frontend-regression) suite=$1 ;;
    *) printf 'Aufruf: %s integration|e2e|auth|meetups|frontend|frontend-regression\n' "$0" >&2; exit 2 ;;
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
export STADTCONNECT_COOKIE_PROFILE=loopback-http
export STADTCONNECT_LOGIN_GLOBAL_PER_MINUTE=120 STADTCONNECT_LOGIN_CLIENTS_PER_15_MINUTES=20
export STADTCONNECT_LOGIN_EMAILS_PER_15_MINUTES=10 STADTCONNECT_RESTORE_GLOBAL_PER_MINUTE=300
export STADTCONNECT_RESTORE_CLIENTS_PER_MINUTE=60 STADTCONNECT_RESTORE_SESSIONS_PER_MINUTE=20
export STADTCONNECT_UNIVERSITY_DOMAINS=stud.th-mannheim.de,stud.hs-mannheim.de
export STADTCONNECT_REGISTER_CLIENTS_PER_HOUR=5 STADTCONNECT_REGISTER_EMAILS_PER_HOUR=3
export STADTCONNECT_REGISTER_GLOBAL_PER_MINUTE=30
export POSTGRES_USER=stadtconnect POSTGRES_DB=stadtconnect
export POSTGRES_TEST_PORT=0 STADTCONNECT_FRONTEND_PORT=0

suffix=$(python3 -c 'from secrets import token_hex; print(token_hex(8))')
project=stadtconnect-$suite-$suffix
set -- -f compose.yaml -f scripts/compose.ephemeral.yaml
if [ "$suite" = integration ] || [ "$suite" = meetups ]; then
    set -- "$@" -f compose.test.yaml
fi
build_flag=--build
if [ -n "${STADTCONNECT_TEST_IMAGE_OVERLAY:-}" ]; then
    set -- "$@" -f "$STADTCONNECT_TEST_IMAGE_OVERLAY"
    build_flag=--no-build
fi

compose() {
    docker compose --env-file /dev/null --project-name "$project" "$@"
}

wait_auth_proxy() {
    # Docker-DNS aktualisiert den Upstream nach Replikatwechseln unabhängig vom Healthcheck.
    healthy=0
    for attempt in 1 2 3 4 5 6 7 8 9 10 11 12; do
        status=$(curl --silent --max-time 4 --output /dev/null --write-out '%{http_code}' \
            -X POST "$STADTCONNECT_ORIGIN/api/auth/register") || status=000
        if [ "$status" = 403 ]; then
            healthy=$((healthy + 1))
            [ "$healthy" -lt 3 ] || return 0
        else
            healthy=0
            sleep 1
        fi
    done
    printf '%s\n' 'Nginx erreicht den gesunden Auth-Upstream nicht stabil' >&2
    return 1
}

test_tls_dir=
cleanup() {
    result=$?
    trap - 0
    if [ "$result" -ne 0 ]; then
        compose "$@" ps -a >&2 || :
        compose "$@" logs --tail 50 >&2 || :
    fi
    if [ "$build_flag" = --build ]; then
        set -- "$@" down --rmi local
    else
        set -- "$@" down
    fi
    if ! compose "$@"; then
        [ "$result" -ne 0 ] || result=1
    fi
    if [ -n "$test_tls_dir" ]; then
        rm -rf -- "$test_tls_dir"
    fi
    exit "$result"
}

trap 'cleanup "$@"' 0
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP

if [ "$suite" = integration ]; then
    compose "$@" up -d "$build_flag" --wait postgres
    address=$(compose "$@" port postgres 5432)
    STADTCONNECT_TEST_DATABASE_URL="postgres://$POSTGRES_USER:$POSTGRES_PASSWORD@$address/$POSTGRES_DB?sslmode=disable" \
        cargo test --locked --manifest-path src/backend/Cargo.toml -p stadtconnect-adapters \
        postgres_migration_seed_and_places_api -- --ignored
elif [ "$suite" = meetups ]; then
    compose "$@" up -d "$build_flag" --wait --scale backend=2
    address=$(compose "$@" port postgres 5432)
    STADTCONNECT_TEST_DATABASE_URL="postgres://$POSTGRES_USER:$POSTGRES_PASSWORD@$address/$POSTGRES_DB?sslmode=disable" \
        cargo test --locked --manifest-path src/backend/Cargo.toml -p stadtconnect-adapters \
        postgres_meetup_upgrade_constraints_and_guest_contract -- --ignored
    address=$(compose "$@" port frontend 8080)
    python3 scripts/test-meetups.py "http://$address" \
        docker compose --env-file /dev/null --project-name "$project" "$@"
elif [ "$suite" = frontend ] || [ "$suite" = frontend-regression ]; then
    export STADTCONNECT_CARTO_BROWSER_KEY=synthetic-browser-key
    compose "$@" up -d "$build_flag" --wait --scale backend=2
    address=$(compose "$@" port frontend 8080)
    export STADTCONNECT_ORIGIN="http://$address"
    compose "$@" up -d --wait --no-deps --scale backend=2 backend
    wait_auth_proxy
    if [ "$suite" = frontend ]; then
        sh scripts/test-release-stack.sh fresh docker compose --env-file /dev/null --project-name "$project" "$@"
    fi
    node StadtConnect/tests/frontend-compose.cjs "$STADTCONNECT_ORIGIN" \
        docker compose --env-file /dev/null --project-name "$project" "$@"
    if [ "$suite" = frontend ]; then
        sh scripts/test-release-stack.sh restore docker compose --env-file /dev/null --project-name "$project" "$@"
    fi
elif [ "$suite" = auth ]; then
    compose "$@" up -d "$build_flag" --wait --scale backend=2
    address=$(compose "$@" port frontend 8080)
    export STADTCONNECT_ORIGIN="http://$address"
    compose "$@" up -d --wait --no-deps --scale backend=2 backend
    wait_auth_proxy
    python3 scripts/test-auth.py "$STADTCONNECT_ORIGIN" \
        docker compose --env-file /dev/null --project-name "$project" "$@"
    node StadtConnect/tests/auth-compose.cjs "$STADTCONNECT_ORIGIN"

    export STADTCONNECT_LOGIN_CLIENTS_PER_15_MINUTES=2 STADTCONNECT_RESTORE_CLIENTS_PER_MINUTE=2
    export STADTCONNECT_LOGIN_EMAILS_PER_15_MINUTES=2 STADTCONNECT_RESTORE_SESSIONS_PER_MINUTE=2
    export STADTCONNECT_LOGIN_GLOBAL_PER_MINUTE=6 STADTCONNECT_RESTORE_GLOBAL_PER_MINUTE=6
    compose "$@" up -d --wait --no-deps --scale backend=2 backend
    STADTCONNECT_AUTH_LIMIT_PROBE=1 python3 scripts/test-auth.py "$STADTCONNECT_ORIGIN" \
        docker compose --env-file /dev/null --project-name "$project" "$@"
    export STADTCONNECT_LOGIN_CLIENTS_PER_15_MINUTES=20 STADTCONNECT_RESTORE_CLIENTS_PER_MINUTE=60
    export STADTCONNECT_LOGIN_EMAILS_PER_15_MINUTES=10 STADTCONNECT_RESTORE_SESSIONS_PER_MINUTE=20
    export STADTCONNECT_LOGIN_GLOBAL_PER_MINUTE=120 STADTCONNECT_RESTORE_GLOBAL_PER_MINUTE=300
    compose "$@" exec -T postgres sh -c 'PGPASSWORD="$POSTGRES_PASSWORD" psql --no-password -h postgres -U "$POSTGRES_USER" -d "$POSTGRES_DB" -v ON_ERROR_STOP=1 -c "DELETE FROM rate_limit_buckets"' >/dev/null

    # Temporäre TLS-Terminierung am selben Nginx, mit der echten Proxy-Konfiguration.
    test_tls_dir=$(mktemp -d)
    export STADTCONNECT_TEST_TLS_DIR="$test_tls_dir"
    openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=127.0.0.1 \
        -addext subjectAltName=IP:127.0.0.1 -keyout "$test_tls_dir/server.key" \
        -out "$test_tls_dir/server.pem" >/dev/null 2>&1
    python3 - "$test_tls_dir/nginx.conf" <<'PYTHON'
from pathlib import Path
from sys import argv

config = Path("StadtConnect/nginx.conf").read_text()
tls = """listen 8080 ssl;
    ssl_certificate /etc/nginx/s13-test.pem;
    ssl_certificate_key /etc/nginx/s13-test.key;"""
Path(argv[1]).write_text(config.replace("listen 8080;", tls))
PYTHON
    # Der Non-Root-Container liest die Mounts auch bei privater Release-Umask.
    # Das sie enthaltende Host-Verzeichnis bleibt privat.
    chmod 644 "$test_tls_dir/server.key" "$test_tls_dir/server.pem" "$test_tls_dir/nginx.conf"
    openssl verify -CAfile "$test_tls_dir/server.pem" "$test_tls_dir/server.pem"
    export STADTCONNECT_TEST_TLS_SPKI
    STADTCONNECT_TEST_TLS_SPKI=$(openssl x509 -in "$test_tls_dir/server.pem" -pubkey -noout |
        openssl pkey -pubin -outform DER | openssl dgst -sha256 -binary | openssl base64 -A)
    # Der bisherige, vom Test selbst reservierte Loopback-Port bleibt erhalten.
    export STADTCONNECT_FRONTEND_PORT="${address##*:}"
    export STADTCONNECT_ORIGIN="https://$address" STADTCONNECT_COOKIE_PROFILE=https
    cat > "$test_tls_dir/compose.yaml" <<'YAML'
services:
  frontend:
    volumes:
      - ${STADTCONNECT_TEST_TLS_DIR}/server.pem:/etc/nginx/s13-test.pem:ro
      - ${STADTCONNECT_TEST_TLS_DIR}/server.key:/etc/nginx/s13-test.key:ro
      - ${STADTCONNECT_TEST_TLS_DIR}/nginx.conf:/etc/nginx/conf.d/default.conf:ro
    healthcheck:
      test: [CMD, wget, -q, -T, "2", --no-check-certificate, -O, /dev/null, "https://127.0.0.1:8080/index.html"]
YAML
    compose "$@" -f "$test_tls_dir/compose.yaml" up -d --wait --scale backend=2
    node StadtConnect/tests/auth-compose.cjs "$STADTCONNECT_ORIGIN"
else
    export STADTCONNECT_CARTO_BROWSER_KEY=synthetic-browser-key
    # Ein fehlgeschlagener Init-Dienst muss die Freigabe des Backends blockieren.
    if compose "$@" -f - up -d "$build_flag" --wait <<'YAML'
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
    wait_auth_proxy
    python3 scripts/test-registration.py "http://$address" \
        docker compose --env-file /dev/null --project-name "$project" "$@"
fi
