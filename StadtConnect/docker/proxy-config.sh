#!/bin/sh
set -eu

proxy_key=${STADTCONNECT_PROXY_KEY:-}
case "$proxy_key" in
    *[!0-9a-fA-F]*)
        echo 'Ungültiges Format für STADTCONNECT_PROXY_KEY' >&2
        exit 1
        ;;
esac
if [ "${#proxy_key}" -ne 64 ]; then
    echo 'STADTCONNECT_PROXY_KEY muss aus 64 Hex-Zeichen bestehen' >&2
    exit 1
fi

umask 077
printf 'proxy_set_header X-StadtConnect-Proxy-Key "%s";\n' "$proxy_key" > /tmp/stadtconnect-proxy-key.conf
