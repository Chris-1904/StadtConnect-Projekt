"""S1.3-Stack-Test mit Nginx, zwei gezielt adressierten Replikaten und PostgreSQL."""

import base64
import concurrent.futures
import hashlib
import http.client
import json
import os
import subprocess
import sys
import time
from threading import Timer
import uuid
from urllib.parse import urlsplit


AUTH = "/api/auth"
LOGIN = AUTH + "/login"
RESTORE = AUTH + "/session/restore"
LOGOUT = AUTH + "/logout"
PASSWORD = " synthetic replica password 🐈 "
EMAIL = "s13-replica@stud.hs-mannheim.de"
ORIGIN = sys.argv[1]
URL = urlsplit(ORIGIN)
COMPOSE = sys.argv[2:]
PRIVATE = [EMAIL, EMAIL.upper(), PASSWORD.strip(), "$argon2id$", "198.51.100.91",
           "forged-test-proxy-key", *(os.environ[name] for name in (
               "POSTGRES_PASSWORD", "STADTCONNECT_APP_PASSWORD", "STADTCONNECT_MIGRATOR_PASSWORD",
               "STADTCONNECT_RATE_LIMIT_KEY", "STADTCONNECT_PROXY_KEY"))]


def compose(*args, body=None):
    run = subprocess.run([*COMPOSE, *args], input=body, capture_output=True, timeout=40)
    assert run.returncode == 0, f"Compose-Testbefehl fehlgeschlagen ({args[0]})"
    return run.stdout


def db(statement):
    return compose("exec", "-T", "postgres", "sh", "-c",
                   'PGPASSWORD="$POSTGRES_PASSWORD" psql --no-password -h postgres -U "$POSTGRES_USER"'
                   ' -d "$POSTGRES_DB" -v ON_ERROR_STOP=1 -Atq',
                   body=(statement + "\n").encode()).decode().strip()


class SocketResponse:
    def __init__(self, stream):
        self.stream = stream

    def makefile(self, _mode):
        return self.stream


def from_replica(index, raw):
    command = [*COMPOSE, "exec", "-T", "--index", str(index), "backend",
               "nc", "-w", "10", "127.0.0.1", "8080"]
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL) as process:
        watchdog = Timer(15, process.kill)
        watchdog.start()
        try:
            # BusyBox beendet nc beim EOF auf stdin, bevor eine Antwort eintreffen kann.
            process.stdin.write(raw)
            process.stdin.flush()
            response = http.client.HTTPResponse(SocketResponse(process.stdout))
            response.begin()
            return response.status, {key.lower(): value for key, value in response.getheaders()}, response.read()
        finally:
            process.stdin.close()
            watchdog.cancel()


def request(path, *, replica=None, data=None, bearer=None, cookie=None, headers=None, method="POST"):
    raw = json.dumps(data).encode() if data is not None else b""
    outgoing = {"Host": URL.netloc, "Origin": ORIGIN, "X-StadtConnect-Intent": "same-origin",
                "Sec-Fetch-Site": "same-origin", "Connection": "close", "Content-Length": str(len(raw))}
    if data is not None:
        outgoing["Content-Type"] = "application/json"
    if bearer is not None:
        outgoing["Authorization"] = "Bearer " + bearer
    if cookie is not None:
        outgoing["Cookie"] = cookie
    outgoing.update(headers or {})
    outgoing = {name: value for name, value in outgoing.items() if value is not None}
    if replica:
        head = "\r\n".join(f"{name}: {value}" for name, value in outgoing.items())
        return from_replica(replica, (f"{method} {path} HTTP/1.1\r\n{head}\r\n\r\n").encode() + raw)
    with_connection = http.client.HTTPConnection(URL.hostname, URL.port, timeout=15)
    try:
        with_connection.request(method, path, body=raw, headers=outgoing)
        response = with_connection.getresponse()
        return response.status, {key.lower(): value for key, value in response.getheaders()}, response.read()
    finally:
        with_connection.close()


def expect(response, status, code=None, challenge=None):
    actual, headers, raw = response
    assert actual == status, (actual, status, "unexpected response status")
    assert headers["cache-control"] == "no-store"
    assert headers["referrer-policy"] == "no-referrer"
    assert uuid.UUID(headers["x-request-id"]).version == 4
    assert "access-control-allow-origin" not in headers
    assert headers.get("www-authenticate") == challenge
    assert all(value.encode() not in raw for value in PRIVATE)
    value = json.loads(raw) if raw else None
    if code:
        assert headers["content-type"] == "application/problem+json"
        assert value["status"] == status and value["code"] == code
        assert value["requestId"] == headers["x-request-id"]
    if status == 429:
        assert int(headers["retry-after"]) > 0
    return headers, value


def login(replica=None, email=EMAIL):
    headers, value = expect(request(LOGIN, replica=replica, data={"email": email, "password": PASSWORD}), 200)
    cookie = headers["set-cookie"].split(";", 1)[0]
    PRIVATE.extend([cookie.split("=")[1], value["accessToken"]])
    return cookie, value


def restore(cookie, replica=None):
    headers, value = expect(request(RESTORE, replica=replica, cookie=cookie), 200)
    assert "set-cookie" not in headers
    PRIVATE.append(value["accessToken"])
    return value


def digest(secret):
    return hashlib.sha256(base64.urlsafe_b64decode(secret + "=")).hexdigest()


def same_problem(left, right):
    left.pop("requestId")
    right.pop("requestId")
    assert left == right


def align_trial_window():
    # Hindert den Transporttest daran, ein Dienstbudget über zwei UTC-Minuten zu verteilen.
    # Ablauf und Quotenränder werden unabhängig davon mit der injizierten Uhr geprüft.
    seconds = float(db("SELECT extract(second FROM clock_timestamp())"))
    if seconds >= 55:
        time.sleep(60 - seconds + 0.1)


def replica_limits():
    # Die bewusst tieferen Budgets werden anschließend wieder auf die Standardwerte gesetzt.
    align_trial_window()
    db("DELETE FROM rate_limit_buckets WHERE scope LIKE 'login-%' OR scope LIKE 'restore-%'")
    assert not db("SELECT 1 WHERE EXISTS (SELECT FROM rate_limit_buckets WHERE scope LIKE 'restore-%')")
    for endpoint, body, valid_status, code in [
        (LOGIN, {}, 400, "VALIDATION_FAILED"), (RESTORE, None, 401, "SESSION_NOT_RESTORABLE"),
    ]:
        for index in range(3):
            response = request(endpoint, replica=1 + index % 2, data=body, headers={
                "X-Forwarded-For": f"198.51.100.{91 + index}", "X-StadtConnect-Proxy-Key": "forged-test-proxy-key",
            })
            if index < 2:
                challenge = 'StadtConnect-Session realm="stadtconnect"' if valid_status == 401 else None
                expect(response, valid_status, code, challenge)
            else:
                expect(response, 429, "RATE_LIMITED")
    counts = db(
        "SELECT scope, count(*) FROM rate_limit_buckets WHERE scope IN ('login-client', 'restore-client') GROUP BY scope ORDER BY scope"
    )
    assert counts == "login-client|1\nrestore-client|1"
    trusted = os.environ["STADTCONNECT_PROXY_KEY"]

    def source(index):
        return {"X-StadtConnect-Proxy-Key": trusted, "X-Forwarded-For": f"192.0.2.{index}"}

    # Adress- und Sitzungslimits greifen auch bei jeweils unterschiedlichen Quellen.
    align_trial_window()
    db("DELETE FROM rate_limit_buckets WHERE scope LIKE 'login-%' OR scope LIKE 'restore-%'")
    email = "s13-limit-unknown@stud.th-mannheim.de"
    for index, variant in enumerate([email, email.upper(), f" {email} "], 1):
        response = request(LOGIN, replica=1 + index % 2, headers=source(index),
                           data={"email": variant, "password": PASSWORD})
        if index < 3:
            expect(response, 401, "AUTH_INVALID_CREDENTIALS", 'StadtConnect-Credentials realm="stadtconnect"')
        else:
            expect(response, 429, "RATE_LIMITED")
    cookie, _ = login(1)
    for index in range(1, 4):
        response = request(RESTORE, replica=1 + index % 2, cookie=cookie, headers=source(index))
        if index < 3:
            expect(response, 200)
        else:
            expect(response, 429, "RATE_LIMITED")

    # Dienstbudgets greifen bei unterschiedlichen Quellen und vor der Verarbeitung von Eingaben.
    for endpoint, body, valid_status, code in [
        (LOGIN, {}, 400, "VALIDATION_FAILED"), (RESTORE, None, 401, "SESSION_NOT_RESTORABLE"),
    ]:
        scope = "login" if endpoint == LOGIN else "restore"
        align_trial_window()
        db(f"DELETE FROM rate_limit_buckets WHERE scope LIKE '{scope}-%'")
        for index in range(1, 8):
            response = request(endpoint, replica=1 + index % 2, data=body, headers=source(index))
            if index < 7:
                challenge = 'StadtConnect-Session realm="stadtconnect"' if valid_status == 401 else None
                expect(response, valid_status, code, challenge)
            else:
                expect(response, 429, "RATE_LIMITED")
        assert db(f"SELECT count(*) FROM rate_limit_buckets WHERE scope = '{scope}-client'") == "6"

    print("S1.3 Quoten: Client, normalisierte Adresse, Sitzung und Dienstbudget auf zwei Replikaten geprüft.")

def main():
    expect(request(AUTH + "/register", data={"email": EMAIL, "password": PASSWORD,
                   "displayName": "Replikatprobe", "birthDate": "2000-02-29"}), 201)
    credentials_challenge = 'StadtConnect-Credentials realm="stadtconnect"'
    wrong = {"email": EMAIL, "password": "synthetic wrong password"}
    unknown = {"email": "s13-unknown@stud.hs-mannheim.de", "password": wrong["password"]}
    _, bad = expect(request(LOGIN, data=wrong), 401, "AUTH_INVALID_CREDENTIALS", credentials_challenge)
    _, missing = expect(request(LOGIN, data=unknown), 401, "AUTH_INVALID_CREDENTIALS", credentials_challenge)
    same_problem(bad, missing)

    cookies = []
    grants = []
    first_cookie, first = login(1, " " + EMAIL.upper() + " ")
    cookies.append(first_cookie)
    grants.append(first)
    stored = db("SELECT encode(s.restore_token_hash,'hex'), encode(t.token_hash,'hex') "
                "FROM sessions s JOIN session_access_tokens t ON t.session_id=s.id")
    assert stored == digest(first_cookie.split("=")[1]) + "|" + digest(first["accessToken"])
    assert db("SELECT bool_and(password_hash LIKE '$argon2id$%') FROM users") == "t"

    for index in (2, 1, 2):
        cookie, grant = login(index)
        cookies.append(cookie)
        grants.append(grant)
    data = {"email": EMAIL, "password": PASSWORD}
    with concurrent.futures.ThreadPoolExecutor(2) as executor:
        pending = [executor.submit(request, LOGIN, replica=index, data=data) for index in (1, 2)]
        results = sorted((future.result() for future in pending), key=lambda response: response[0])
    headers, fifth = expect(results[0], 200)
    cookies.append(headers["set-cookie"].split(";", 1)[0])
    grants.append(fifth)
    PRIVATE.extend([cookies[-1].split("=")[1], fifth["accessToken"]])
    expect(results[1], 409, "SESSION_LIMIT_REACHED")
    assert db("SELECT count(*) FROM sessions") == "5"

    for headers in [
        {"Origin": "http://127.0.0.1:9"}, {"Origin": None}, {"Origin": "null"},
        {"Host": "outside.invalid"}, {"Sec-Fetch-Site": "same-site"},
        {"Sec-Fetch-Site": "cross-site"}, {"X-StadtConnect-Intent": None},
    ]:
        expect(request(RESTORE, cookie=first_cookie, headers=headers), 403, "CSRF_REJECTED")
    expect(request(RESTORE, method="OPTIONS", headers={"Origin": "http://outside.invalid",
                   "Access-Control-Request-Method": "POST", "Access-Control-Request-Headers": "x-stadtconnect-intent"}),
           405, "METHOD_NOT_ALLOWED")
    with concurrent.futures.ThreadPoolExecutor(2) as executor:
        both = list(executor.map(lambda index: restore(first_cookie, index), (1, 2)))
    assert both[0]["accessToken"] != both[1]["accessToken"]
    assert all((grant["sessionId"], grant["sessionExpiresAt"]) ==
               (first["sessionId"], first["sessionExpiresAt"]) for grant in both)
    assert db("SELECT count(*) FROM sessions") == "5"

    challenge = 'Bearer realm="stadtconnect", error="invalid_token"'
    expect(request(LOGOUT, cookie=first_cookie), 401, "AUTH_REQUIRED", 'Bearer realm="stadtconnect"')
    expect(request(LOGOUT, bearer="a" * 42), 401, "AUTH_INVALID_TOKEN", challenge)
    with concurrent.futures.ThreadPoolExecutor(2) as executor:
        logout = executor.submit(request, LOGOUT, replica=1, bearer=both[0]["accessToken"])
        race = executor.submit(request, RESTORE, replica=2, cookie=first_cookie)
        expect(logout.result(), 204)
        result = race.result()
    if result[0] == 200:
        _, raced = expect(result, 200)
        PRIVATE.append(raced["accessToken"])
        both.append(raced)
    else:
        expect(result, 401, "SESSION_NOT_RESTORABLE", 'StadtConnect-Session realm="stadtconnect"')
    for grant in [first, *both]:
        expect(request(LOGOUT, replica=2, bearer=grant["accessToken"]), 401, "AUTH_INVALID_TOKEN", challenge)
    expect(request(RESTORE, replica=1, cookie=first_cookie), 401, "SESSION_NOT_RESTORABLE",
           'StadtConnect-Session realm="stadtconnect"')
    assert db("SELECT count(*) FROM sessions") == "4"

    renewed = restore(cookies[1], 2)
    assert renewed["sessionId"] == grants[1]["sessionId"]
    compose("restart", "backend")
    compose("up", "-d", "--wait", "--scale", "backend=2")
    after = restore(cookies[-1], 1)
    assert after["sessionId"] == grants[-1]["sessionId"]
    assert after["sessionExpiresAt"] == grants[-1]["sessionExpiresAt"]

    # Container-Readiness und die Aktualisierung des Nginx-DNS-Upstreams laufen unabhängig.
    # Die Origin-/Intent-Prüfung antwortet ohne Datenbankzugriff und Quotenverbrauch.
    for attempt in range(20):
        response = request(LOGIN, headers={"X-StadtConnect-Intent": None})
        if response[0] == 403:
            expect(response, 403, "CSRF_REJECTED")
            break
        assert response[0] in (502, 504), "Unerwartete Antwort während der Upstream-Aktualisierung"
        time.sleep(1)
    else:
        raise AssertionError("Nginx erreicht den Auth-Upstream nach dem Neustart nicht")

    compose("pause", "postgres")
    try:
        expect(request(LOGIN, data=data), 503, "SERVICE_UNAVAILABLE")
        expect(request(RESTORE, cookie=cookies[-1]), 503, "SERVICE_UNAVAILABLE")
        expect(request(LOGOUT, bearer=after["accessToken"]), 503, "SERVICE_UNAVAILABLE")
    finally:
        compose("unpause", "postgres")
    assert restore(cookies[-1])["sessionId"] == after["sessionId"]

    for service in ("backend", "frontend", "postgres", "provision", "migrate"):
        logs = compose("logs", "--no-color", "--no-log-prefix", service)
        assert all(value.encode() not in logs for value in PRIVATE), f"Private Daten im Log von {service}"
    for index in (1, 2):
        status, _, text = request("/metrics", replica=index, method="GET")
        assert status == 200 and b"stadtconnect_http_requests_total" in text
        assert all(value.encode() not in text for value in PRIVATE)
    print("S1.3 Compose: echter DB-Pfad, Digests, Quellgrenze, Sitzungskapazität, Restore, paralleler Logout und Neustart geprüft.")


if __name__ == "__main__":
    replica_limits() if os.environ.get("STADTCONNECT_AUTH_LIMIT_PROBE") else main()
