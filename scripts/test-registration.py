"""Exercise registration through Nginx and two independent backend processes."""

import http.client
import json
import os
import re
import subprocess
import sys
import uuid
from urllib.parse import urlsplit


PATH = "/api/auth/register"
EMAIL = "compose-registration@stud.hs-mannheim.de"
PASSWORD = " synthetic compose 🐈 registration "
BIRTH_DATE = "2000-02-29"


def compose(*args, body=None):
    return subprocess.run(COMPOSE + list(args), capture_output=True, text=True,
                          input=body, timeout=30)


def registration(email=EMAIL):
    return json.dumps({"displayName": "Synthetische Testperson", "email": email,
                       "birthDate": BIRTH_DATE, "password": PASSWORD})


def proxy(method, body, **headers):
    connection = http.client.HTTPConnection(URL.hostname, URL.port, timeout=15)
    try:
        connection.request(method, PATH, body=body, headers=headers,
                           encode_chunked=not isinstance(body, (str, bytes)))
        response = connection.getresponse()
        return response.status, {key.lower(): value for key, value in response.getheaders()}, response.read()
    finally:
        connection.close()


def replica(index, path, body=None, forwarded=None):
    command = ["exec", "-T", "--index", str(index), "backend", "wget", "-S", "-T", "8", "-O", "-"]
    if body is not None:
        command.extend(["--post-file", "/dev/stdin", "--header", "Content-Type: application/json",
                        "--header", f"Origin: {ORIGIN}", "--header", "X-StadtConnect-Intent: same-origin",
                        "--header", f"X-Forwarded-For: {forwarded}"])
    result = compose(*command, f"http://127.0.0.1:8080{path}", body=body)
    statuses = re.findall(r"\bHTTP/1\.[01] (\d{3})", result.stderr, re.MULTILINE)
    assert statuses, f"HTTP status missing for backend replica {index}"
    return int(statuses[-1]), result.stdout


def check(status, headers, raw, expected, code=None):
    assert status == expected, (status, expected)
    assert headers["cache-control"] == "no-store"
    assert "set-cookie" not in headers
    assert "access-control-allow-origin" not in headers
    identifier = headers["x-request-id"]
    assert uuid.UUID(identifier).version == 4
    body = json.loads(raw)
    for private in (EMAIL, PASSWORD.strip(), BIRTH_DATE, "$argon2id$", "192.0.2.77"):
        assert private not in raw.decode()
    if code is None:
        assert headers["content-type"] == "application/json"
        assert set(body) == {"id", "displayName", "createdAt"}
    else:
        assert headers["content-type"] == "application/problem+json"
        assert (body["code"], body["requestId"], body["status"]) == (code, identifier, expected)
    return identifier


def main():
    allowed = {"Content-Type": "application/json", "Origin": ORIGIN,
               "X-StadtConnect-Intent": "same-origin", "Sec-Fetch-Site": "same-origin"}
    foreign = dict(allowed, Origin="http://external.invalid")
    check(*proxy("POST", registration(), **foreign), 403, "CSRF_REJECTED")
    check(*proxy("OPTIONS", "", Origin="http://external.invalid",
                 **{"Access-Control-Request-Method": "POST",
                    "Access-Control-Request-Headers": "content-type,x-stadtconnect-intent"}),
          405, "METHOD_NOT_ALLOWED")
    success = check(*proxy("POST", registration(), **allowed), 201)
    duplicate = check(*proxy("POST", registration(EMAIL.upper()), **allowed), 409, "EMAIL_ALREADY_REGISTERED")
    check(*proxy("POST", (b" " * length for length in (4096, 4096, 1)), **allowed), 413, "PAYLOAD_TOO_LARGE")
    check(*proxy("POST", registration("compose@stud.hs-mannheim.de.example"), **allowed), 400, "VALIDATION_FAILED")
    check(*proxy("POST", registration("compose-invalid@stud.th-mannheim.de"),
                 **dict(allowed, **{"Content-Type": "application/x-www-form-urlencoded"})), 415, "UNSUPPORTED_MEDIA_TYPE")
    status, headers, raw = proxy("POST", registration("compose-limit@stud.th-mannheim.de"),
                                 **dict(allowed, **{"X-Forwarded-For": "192.0.2.77",
                                                    "X-StadtConnect-Proxy-Key": "synthetic-untrusted"}))
    check(status, headers, raw, 429, "RATE_LIMITED")
    assert 1 <= int(headers["retry-after"]) <= 3600

    # Die beiden direkten Sockets verwenden dieselbe Quell-IP, unabhängig vom
    # manipulierten Weiterleitungsheader und unabhängig vom Nginx-Quellbucket.
    for attempt in range(6):
        index = 1 + attempt % 2
        status, _ = replica(index, PATH, "{}", f"192.0.2.{10 + attempt}")
        assert status == (400 if attempt < 5 else 429), (attempt, status)

    result = compose("restart", "backend")
    assert result.returncode == 0
    result = compose("up", "-d", "--wait", "--scale", "backend=2")
    assert result.returncode == 0
    assert replica(1, PATH, "{}", "198.51.100.10")[0] == 429

    db = compose("exec", "-T", "postgres", "sh", "-c",
                 'PGPASSWORD="$POSTGRES_PASSWORD" psql --no-password -h postgres -U "$POSTGRES_USER"'
                 ' -d "$POSTGRES_DB" -Atq',
                 body="SELECT count(*), count(DISTINCT email_normalized), "
                      "bool_and(password_hash LIKE '$argon2id$%') FROM users;\n")
    assert db.returncode == 0
    assert db.stdout.strip() == "2|2|t"

    private = (EMAIL, EMAIL.upper(), PASSWORD.strip(), BIRTH_DATE, "$argon2id$", "192.0.2.77",
               "synthetic-untrusted", "synthetic browser password", "browser-adult@stud.th-mannheim.de",
               *(os.environ[name] for name in ("POSTGRES_PASSWORD", "STADTCONNECT_APP_PASSWORD",
                 "STADTCONNECT_MIGRATOR_PASSWORD", "STADTCONNECT_RATE_LIMIT_KEY", "STADTCONNECT_PROXY_KEY")))
    for service in ("backend", "frontend", "postgres", "provision", "migrate"):
        result = compose("logs", "--no-color", "--no-log-prefix", service)
        assert result.returncode == 0
        logs = result.stdout + result.stderr
        assert all(value not in logs for value in private), f"Private data in {service} logs"
        if service == "backend":
            assert success in logs and duplicate in logs

    for index in (1, 2):
        status, metrics = replica(index, "/metrics")
        assert status == 200 and "stadtconnect_http_requests_total" in metrics
        assert all(value not in metrics for value in (*private, success, duplicate))

    print("Compose-Registrierung bestanden. Proxy, Origin, Größenlimit, private Antworten, "
          "gemeinsame Quote über zwei Prozesse, Neustart und Datensparsamkeit geprüft.")


if __name__ == "__main__":
    ORIGIN = sys.argv[1]
    URL = urlsplit(ORIGIN)
    COMPOSE = sys.argv[2:]
    main()
