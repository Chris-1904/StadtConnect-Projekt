#!/bin/sh
set -eu

browser_key=${STADTCONNECT_CARTO_BROWSER_KEY:-}
case "$browser_key" in
    *[!A-Za-z0-9._~-]*)
        echo 'Ungültiges Format für STADTCONNECT_CARTO_BROWSER_KEY' >&2
        exit 1
        ;;
esac
printf 'globalThis.STADTCONNECT_CARTO_BROWSER_KEY = "%s";\n' "$browser_key" > /tmp/stadtconnect-map-config.js
