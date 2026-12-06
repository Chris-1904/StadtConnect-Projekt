"""HTTP-Vertragstest für Gastansichten, Anlage und Teilnahme im isolierten Stack."""

from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone
import json
import os
from secrets import token_hex
import subprocess
import sys
from threading import Barrier
from time import monotonic, sleep
import urllib.error
import urllib.request
from uuid import UUID


def request(path, status=200, method="GET", data=None, headers=None, with_headers=False, endpoint=None):
    req = urllib.request.Request(
        (endpoint or origin) + path, data=data, method=method, headers=headers or {}
    )
    try:
        response = urllib.request.urlopen(req, timeout=5)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        expected = status if isinstance(status, tuple) else (status,)
        status = response.status
        assert status in expected, (method, path, status, expected)
        if path.startswith("/api/meetups"):
            assert response.headers["Cache-Control"] == "no-store"
            assert UUID(response.headers["X-Request-ID"]).version == 4
        raw = response.read()
        if method == "HEAD":
            assert raw == b""
            return None
        if status == 204:
            assert raw == b""
            return None
        body = json.loads(raw)
        if path.startswith("/api/meetups"):
            assert response.headers["Content-Type"] == (
                "application/problem+json" if status >= 400 else "application/json"
            )
            if status >= 400:
                assert body["requestId"] == response.headers["X-Request-ID"]
        return (body, response.headers) if with_headers else body


origin, *compose = sys.argv[1:]
assert len(request("/api/places")) == 25
assert request("/api/meetups") == {"items": [], "nextCursor": None}
psql = [
    *compose, "exec", "-T", "postgres", "sh", "-c",
    'PGPASSWORD="$POSTGRES_PASSWORD" psql --no-password -h postgres '
    '-U "$POSTGRES_USER" -d "$POSTGRES_DB" -v ON_ERROR_STOP=1 -X -qAt',
]
subprocess.run(
    psql,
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


# Der Test nutzt den dynamischen Proxy-Port und sendet den fest konfigurierten Auth-Host.
auth_origin = os.environ["STADTCONNECT_ORIGIN"]
auth_headers = {
    "Host": auth_origin.split("://", 1)[1],
    "Origin": auth_origin,
    "X-StadtConnect-Intent": "same-origin",
    "Content-Type": "application/json",
}
email = f"s15-{token_hex(6)}@stud.th-mannheim.de"
password = "s15-synthetic-" + token_hex(16)
display_name = "S1.5 Synthetisches Konto"
marker = "s15-treffentext-" + token_hex(12)
credentials = {"email": email, "password": password}

def json_body(body):
    return json.dumps(body).encode()

registered = request("/api/auth/register", 201, "POST", json_body({
    **credentials, "displayName": display_name, "birthDate": "2000-02-29",
}), auth_headers)
session = request("/api/auth/login", 200, "POST", json_body(credentials), auth_headers)
bearer = session["accessToken"]
headers = {"Authorization": f"Bearer {bearer}", "Content-Type": "application/json"}
start = datetime.now(timezone.utc) + timedelta(days=1)
payload = {
    "kind": "study", "category": "Bibliotheken", "title": f" {marker} ",
    "placeId": item["place"]["id"], "startsAt": start.isoformat().replace("+00:00", "Z"),
    "endsAt": None, "meetingPoint": "Eingang", "maxParticipants": 50, "topic": " Analysis ",
}
missing, challenge = request(
    "/api/meetups", 401, "POST", json_body(payload), {"Content-Type": "application/json"}, True
)
assert missing["code"] == "AUTH_REQUIRED"
assert challenge["WWW-Authenticate"] == 'Bearer realm="stadtconnect"'
for input_body, code in [
    ({**payload, "hostId": "00000000-0000-0000-0000-000000000001"}, "MALFORMED_REQUEST"),
    ({**payload, "placeId": "synthetisch-unbekannt"}, "VALIDATION_FAILED"),
]:
    assert request("/api/meetups", 400, "POST", json_body(input_body), headers)["code"] == code
assert request("/api/meetups", 413, "POST", b" " * 8193, headers)["code"] == "PAYLOAD_TOO_LARGE"
assert request(
    "/api/meetups", 415, "POST", b"{}", {**headers, "Content-Type": "text/plain"}
)["code"] == "UNSUPPORTED_MEDIA_TYPE"

created, created_headers = request("/api/meetups", 201, "POST", json_body(payload), headers, True)
location = created_headers["Location"]
assert location == "/api/meetups/" + str(UUID(created["id"]))
assert created["title"] == marker and created["topic"] == "Analysis"
assert created["availablePlaces"] == 49 and created["level"] is None
assert created["host"] == {"displayName": display_name}
assert created == request(location)
assert any(entry["id"] == created["id"] for entry in request("/api/meetups")["items"])
request(location, method="HEAD")
request("/api/auth/logout", 204, "POST", b"", {**auth_headers, "Authorization": headers["Authorization"]})
revoked, revoked_headers = request("/api/meetups", 401, "POST", json_body(payload), headers, True)
assert revoked["code"] == "AUTH_INVALID_TOKEN"
assert revoked_headers["WWW-Authenticate"] == 'Bearer realm="stadtconnect", error="invalid_token"'
assert request(location) == created

def register_participant():
    credentials = {
        "email": f"s16-{token_hex(6)}@stud.th-mannheim.de",
        "password": "s16-synthetic-" + token_hex(16),
    }
    name = "S1.6 " + token_hex(8)
    account = request("/api/auth/register", 201, "POST", json_body({
        **credentials, "displayName": name, "birthDate": "2000-02-29",
    }), auth_headers)
    session = request("/api/auth/login", 200, "POST", json_body(credentials), auth_headers)
    secrets = (*credentials.values(), name, account["id"], session["sessionId"], session["accessToken"])
    return {"Authorization": f"Bearer {session['accessToken']}"}, secrets


host_session = request("/api/auth/login", 200, "POST", json_body(credentials), auth_headers)
host_headers = {"Authorization": f"Bearer {host_session['accessToken']}"}
competition, _ = request(
    "/api/meetups", 201, "POST", json_body({**payload, "maxParticipants": 2}),
    {**host_headers, "Content-Type": "application/json"}, True,
)
race_id = str(UUID(competition["id"]))
race_detail = f"/api/meetups/{race_id}"
participants = f"{race_detail}/participants"
own = participants + "/me"
left, left_secrets = register_participant()
right, right_secrets = register_participant()
assert request(own, headers=host_headers)["status"] == "host"
assert request(own, headers=left) == {"meetupId": race_id, "status": "none", "joinedAt": None}
assert request(own, 403, "DELETE", headers=host_headers)["code"] == "HOST_WITHDRAWAL_FORBIDDEN"
assert request(own, 401)["code"] == "AUTH_REQUIRED"

replicas = [
    "http://" + subprocess.check_output(
        [*compose, "port", "--index", str(index), "backend", "8080"], text=True
    ).strip()
    for index in (1, 2)
]
assert len(set(replicas)) == 2
barrier = Barrier(2)


def join_on_replica(endpoint, headers):
    barrier.wait(timeout=2)
    return request(participants, (201, 409), "POST", headers=headers, with_headers=True, endpoint=endpoint)


with subprocess.Popen(psql, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as gate:
    gate.stdin.write(f"BEGIN; SELECT id FROM meetups WHERE id = '{race_id}' FOR UPDATE;\n")
    gate.stdin.flush()
    assert gate.stdout.readline().strip() == race_id
    with ThreadPoolExecutor(max_workers=2) as workers:
        futures = [workers.submit(join_on_replica, endpoint, headers)
                   for endpoint, headers in zip(replicas, (left, right))]
        try:
            until = monotonic() + 0.8
            waiting = 0
            while monotonic() < until and waiting < 2:
                gate.stdin.write("SELECT pg_stat_clear_snapshot();\n")
                gate.stdin.write(
                    "SELECT count(DISTINCT client_addr) FROM pg_stat_activity "
                    "WHERE wait_event_type = 'Lock' AND query LIKE "
                    "'SELECT id FROM meetups WHERE id = $1 FOR UPDATE%';\n"
                )
                gate.stdin.flush()
                assert gate.stdout.readline() == "\n"
                waiting = int(gate.stdout.readline())
                if waiting < 2:
                    sleep(0.01)
            assert waiting == 2, "Beide Backend-Replikate müssen gleichzeitig an der Treffenssperre warten"
        finally:
            gate.stdin.write("COMMIT;\n")
            gate.stdin.close()
        results = [future.result() for future in futures]
assert gate.returncode == 0
assert sorted(body.get("code", "") for body, _ in results) == ["", "MEETUP_FULL"]
for (body, response_headers), caller in zip(results, (left, right)):
    if body.get("code") == "MEETUP_FULL":
        loser = caller
    else:
        winner = caller
        assert response_headers["Location"] == own
        assert set(body) == {"meetupId", "status", "joinedAt"}
        assert body["status"] == "confirmed" and body["meetupId"] == race_id
        assert datetime.fromisoformat(body["joinedAt"]).utcoffset() == timedelta(0)
        assert request(own, headers=caller) == body

assert request(race_detail)["availablePlaces"] == 0
request(own, method="HEAD", headers=winner)
assert request(participants, 409, "POST", headers=winner)["code"] == "ALREADY_JOINED"
request(own, 204, "DELETE", headers=loser)
assert request(race_detail)["availablePlaces"] == 0
request(own, 204, "DELETE", headers=winner)
request(own, 204, "DELETE", headers=winner)
assert request(own, headers=winner)["status"] == "none"
assert request(race_detail)["availablePlaces"] == 1
request(participants, 201, "POST", headers=loser)
assert request(race_detail)["availablePlaces"] == 0
print("Teilnahmevertrag über Nginx und Konkurrenz um den letzten Platz über zwei Replikate erfolgreich.")

for service in ("backend", "frontend", "postgres"):
    logs = subprocess.check_output(
        [*compose, "logs", "--no-color", "--no-log-prefix", service]
    ).decode(errors="replace")
    private = (email, password, display_name, bearer, registered["id"], session["sessionId"], marker,
               host_session["accessToken"], host_session["sessionId"], *left_secrets, *right_secrets, race_id)
    assert all(value not in logs for value in private), f"Private Daten im Log von {service}"
    if service == "backend":
        assert created_headers["X-Request-ID"] in logs
        assert revoked_headers["X-Request-ID"] in logs

print("Geschützte Anlage, öffentliche Projektion, Widerruf und datensparsame Logs über Nginx erfolgreich.")
