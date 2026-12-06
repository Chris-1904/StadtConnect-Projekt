#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ -f .env ]; then
    printf '%s\n' 'Vorhandene .env bleibt erhalten.'
    exit 0
fi
umask 077
temporary=$(mktemp .env.XXXXXX)
trap 'rm -f -- "$temporary"' EXIT
{
    for variable in POSTGRES_PASSWORD STADTCONNECT_MIGRATOR_PASSWORD STADTCONNECT_APP_PASSWORD \
        STADTCONNECT_RATE_LIMIT_KEY STADTCONNECT_PROXY_KEY; do
        value=$(openssl rand -hex 32)
        printf '%s=%s\n' "$variable" "$value"
    done
} > "$temporary"
ln -T -- "$temporary" .env
