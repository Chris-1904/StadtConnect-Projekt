#!/bin/sh
set -eu
mode=$1
shift

case "$mode" in
    fresh)
        "$@" ps --format json | python3 -c '
import json, sys

rows = [json.loads(line) for line in sys.stdin if line.strip()]
if len(rows) == 1 and isinstance(rows[0], list):
    rows = rows[0]
published = [(row["Service"], port["URL"], port["TargetPort"])
             for row in rows for port in row.get("Publishers") or [] if port["PublishedPort"]]
assert published == [("frontend", "127.0.0.1", 8080)], published
'
        "$@" exec -T backend sh -c 'test -z "${STADTCONNECT_MIGRATOR_PASSWORD+x}${POSTGRES_PASSWORD+x}"'
        backend_version=$("$@" exec -T backend stadtconnect-server --version)
        if [ -n "${STADTCONNECT_RELEASE_VERSION:-}" ]; then
            test "$backend_version" = "$STADTCONNECT_RELEASE_VERSION"
        fi
        printf 'StadtConnect-Backend %s\n' "$backend_version"
        "$@" exec -T frontend nginx -v
        "$@" exec -T postgres postgres --version
        "$@" exec -T postgres sh -eu -c '
            export PGPASSWORD="$POSTGRES_PASSWORD" PGUSER="$POSTGRES_USER" PGDATABASE="$POSTGRES_DB"
            psql -h postgres -At -v ON_ERROR_STOP=1 <<SQL
SELECT (SELECT count(*) FROM places),
       (SELECT count(*) FROM users),
       (SELECT count(*) FROM meetups),
       (SELECT count(*) FROM participations),
       (SELECT count(*) FROM sessions),
       (SELECT count(*) FROM session_access_tokens);
SQL
        ' | grep -Fxq '25|0|0|0|0|0'
        printf '%s\n' 'Neuinstallation mit 25 Orten, leerem Fachbestand und ausschließlich Loopback-Frontend geprüft.'
        ;;
    restore)
        "$@" exec -T postgres sh -eu -c '
            export PGPASSWORD="$POSTGRES_PASSWORD" PGUSER="$POSTGRES_USER" PGDATABASE="$POSTGRES_DB"
            backup=$(mktemp)
            trap '\''rm -f -- "$backup"'\'' EXIT
            pg_dump -h postgres --format custom --file "$backup"
            createdb -h postgres stadtconnect_restore
            pg_restore -h postgres --exit-on-error --dbname stadtconnect_restore "$backup"
            signature() {
                psql -h postgres -d "$1" -At -v ON_ERROR_STOP=1 <<SQL
SELECT count(*), md5(string_agg(to_jsonb(p)::text, chr(10) ORDER BY id)) FROM places p;
SELECT count(*), md5(string_agg(to_jsonb(u)::text, chr(10) ORDER BY id)) FROM users u;
SELECT count(*), md5(string_agg(to_jsonb(m)::text, chr(10) ORDER BY id)) FROM meetups m;
SELECT count(*), md5(string_agg(to_jsonb(p)::text, chr(10) ORDER BY meetup_id, user_id)) FROM participations p;
SELECT md5(string_agg(to_jsonb(m)::text, chr(10) ORDER BY version)) FROM _sqlx_migrations m;
SQL
            }
            original=$(signature "$POSTGRES_DB")
            restored=$(signature stadtconnect_restore)
            test "$original" = "$restored"
            psql -h postgres -d stadtconnect_restore -At -v ON_ERROR_STOP=1 <<SQL | grep -Fxq t
SELECT has_table_privilege(\$\$stadtconnect_app\$\$, \$\$public.places\$\$, \$\$SELECT\$\$)
   AND NOT has_table_privilege(\$\$stadtconnect_app\$\$, \$\$public.places\$\$, \$\$UPDATE\$\$)
   AND NOT has_table_privilege(\$\$stadtconnect_app\$\$, \$\$public._sqlx_migrations\$\$, \$\$SELECT\$\$);
SQL
        '
        printf '%s\n' 'Sicherung in separater Testdatenbank wiederhergestellt. Katalog, Fachbestand, Historie und App-Rechte geprüft.'
        ;;
    *) exit 2 ;;
esac
