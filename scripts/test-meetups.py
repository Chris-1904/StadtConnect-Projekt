"""Gezielter HTTP-Vertragstest für Gastansichten durch Nginx im isolierten Stack."""

import json
import subprocess
import sys
import urllib.error
import urllib.request
from uuid import UUID


def request(path, status=200, method="GET"):
    req = urllib.request.Request(origin + path, method=method)
    try:
        response = urllib.request.urlopen(req, timeout=5)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        assert response.status == status, (method, path, response.status)
        if path.startswith("/api/meetups"):
            assert response.headers["Cache-Control"] == "no-store"
            assert UUID(response.headers["X-Request-ID"]).version == 4
        raw = response.read()
        if method == "HEAD":
            assert raw == b""
            return None
        return json.loads(raw)


origin, *compose = sys.argv[1:]
assert len(request("/api/places")) == 25
assert request("/api/meetups") == {"items": [], "nextCursor": None}
subprocess.run(
    [
        *compose, "exec", "-T", "postgres", "sh", "-c",
        'PGPASSWORD="$POSTGRES_PASSWORD" psql --no-password -h postgres '
        '-U "$POSTGRES_USER" -d "$POSTGRES_DB" -v ON_ERROR_STOP=1',
    ],
    input="""
        BEGIN;
        INSERT INTO users VALUES ('00000000-0000-0000-0000-000000000001',
            'Synthetischer Host', 'compose-test@stud.th-mannheim.de', '2000-01-01',
            'synthetic-hash', now());
        INSERT INTO meetups (id, host_id, place_id, kind, category, title, starts_at, meeting_point,
            max_participants, topic, created_at)
        VALUES ('00000000-0000-0000-0000-000000000002', '00000000-0000-0000-0000-000000000001',
            'ma_library_neckarau', 'study', 'Bibliotheken', 'Lerntreffen', now() + interval '1 day',
            'Eingang', 2, 'Analysis', now());
        INSERT INTO participations VALUES ('00000000-0000-0000-0000-000000000002',
            '00000000-0000-0000-0000-000000000001', now());
        COMMIT;
    """,
    text=True,
    stdout=subprocess.DEVNULL,
    check=True,
)
listing = request("/api/meetups?type=study&category=Bibliotheken&district=Neckarau&limit=1")
[item] = listing["items"]
assert listing["nextCursor"] is None
assert item["availablePlaces"] == 1 and item["endsAt"] is None
detail_path = "/api/meetups/" + item["id"]
detail = request(detail_path)
assert detail == {
    **item,
    "host": {"displayName": "Synthetischer Host"},
    "meetingPoint": "Eingang",
    "topic": "Analysis",
    "level": None,
    "description": None,
}
request("/api/meetups", method="HEAD")
request(detail_path, method="HEAD")
assert request("/api/meetups?limit=0", 400)["code"] == "VALIDATION_FAILED"
assert request("/api/meetups/00000000-0000-0000-0000-000000000003", 404)["code"] == "MEETUP_NOT_FOUND"
request("/api/meetups/ungueltig", 400, "HEAD")
print("Gast-HTTP-Vertrag über Nginx, Axum und PostgreSQL erfolgreich.")
