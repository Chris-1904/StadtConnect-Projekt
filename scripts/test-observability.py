"""Verify operational endpoints on the ephemeral Compose stack started by test-compose.sh."""

import http.client
import json
import os
import re
import subprocess
import sys
import time
import uuid
from urllib.parse import urlsplit


def compose(*args):
    return subprocess.run(COMPOSE + list(args), capture_output=True, text=True, timeout=20)


def internal(path, expected, service="backend"):
    host = "127.0.0.1" if service == "backend" else "backend"
    result = compose("exec", "-T", service, "wget", "-T", "8", "-S", "-O", "-", f"http://{host}:8080{path}")
    assert re.search(rf"HTTP/1\.[01] {expected}\b", result.stderr), f"{service}: {path}, expected {expected}"
    assert (result.returncode == 0) == (expected == 200)
    return result


def public(method, path, *, headers=None, body=None, timeout=10):
    connection = http.client.HTTPConnection(ORIGIN.hostname, ORIGIN.port, timeout=timeout)
    try:
        connection.request(method, path, body=body, headers=headers or {})
        response = connection.getresponse()
        return response.status, response.getheader("X-Request-ID"), response.read()
    finally:
        connection.close()


def tracked_request(tracked, expected, method, path, route, **kwargs):
    status, request_id, body = public(method, path, **kwargs)
    assert status == expected, (method, route, status, expected)
    assert uuid.UUID(request_id).version == 4
    assert request_id not in tracked
    tracked[request_id] = (method, route, expected)
    return body


def scrape():
    result = internal("/metrics", 200, service="frontend")
    assert "content-type: text/plain; version=0.0.4" in result.stderr.lower()
    samples = {}
    for line in result.stdout.splitlines():
        if line and not line.startswith("#"):
            key, value = line.rsplit(" ", 1)
            samples[key] = float(value)
    return samples, result.stdout


def delta(before, after, name, **labels):
    values = ",".join(f'{key}="{value}"' for key, value in sorted(labels.items()))
    sample = f"stadtconnect_http_{name}{{{values}}}"
    return after[sample] - before.get(sample, 0)


def wait_for_health(expected):
    deadline = time.monotonic() + 55
    while time.monotonic() < deadline:
        result = compose("ps", "--format", "{{.Health}}", "backend")
        assert result.returncode == 0
        if result.stdout.strip() == expected:
            return
        time.sleep(1)
    raise AssertionError(f"Expected Compose backend health state: {expected}")


def check_logs(tracked, private, proxy_status):
    for service in ("backend", "frontend"):
        result = compose("logs", "--no-color", "--no-log-prefix", service)
        assert result.returncode == 0
        raw = result.stdout + result.stderr
        assert all(value not in raw for value in private), f"Sensitive value in {service} logs"
        if service == "backend":
            events = [json.loads(line) for line in raw.splitlines() if line.strip()]
        else:
            failures = [json.loads(line) for line in raw.splitlines() if line.startswith("{")]

    time_fields = {
        "upstream_connect_time_seconds", "upstream_header_time_seconds",
        "upstream_response_time_seconds",
    }
    assert {event["status"] for event in failures} == {503, proxy_status}
    for event in failures:
        assert set(event) == {
            "timestamp", "event", "upstream", "status", "upstream_status",
            "request_time_seconds", *time_fields,
        }
        assert event["timestamp"] and event["event"] == "proxy_failure"
        assert event["upstream"] == "backend" and event["request_time_seconds"] >= 0
        assert re.fullmatch(r"[-0-9,: ]+", event["upstream_status"])
        for field in time_fields:
            assert re.fullmatch(r"[-0-9.,: ]+", event[field])
        if event["status"] == 503:
            assert event["upstream_status"] == "503"
            assert float(event["upstream_header_time_seconds"]) >= 0
        else:
            assert event["upstream_header_time_seconds"] == "-"

    fields = [event["fields"] for event in events]
    migrator = compose("logs", "--no-color", "--no-log-prefix", "migrate")
    assert migrator.returncode == 0
    assert any(json.loads(line)["fields"].get("inserted_places") == 25
               for line in migrator.stdout.splitlines() if line.strip())
    assert any(event.get("message") == "StadtConnect-Server lauscht" for event in fields)
    for event in events:
        assert event["timestamp"] and event["target"]
        if event["level"] != "INFO":
            assert event["level"] == "ERROR"
            assert event["fields"] == {"message": "Abgelaufene Registrierungsquoten konnten nicht bereinigt werden"}

    requests = {}
    for entry in fields:
        if entry["message"] == "HTTP request completed":
            assert set(entry) == {"message", "method", "route", "status", "duration_ms", "request_id"}
            assert entry["duration_ms"] >= 0
            assert uuid.UUID(entry["request_id"]).version == 4
            assert entry["request_id"] not in requests
            requests[entry["request_id"]] = (entry["method"], entry["route"], entry["status"])

    assert all(requests.get(request_id) == expected for request_id, expected in tracked.items())
    assert ("GET", "/ready", 503) in requests.values()
    assert ("GET", "/metrics", 200) in requests.values()


def main():
    for service in ("backend", "postgres"):
        result = compose("ps", "--format", "{{json .Publishers}}", service)
        assert result.returncode == 0
        publishers = json.loads(result.stdout) or []
        assert not any(port["PublishedPort"] for port in publishers), f"{service} port published"
    assert json.loads(internal("/health", 200).stdout) == {"status": "ok"}
    assert json.loads(internal("/ready", 200).stdout) == {"status": "ready"}
    for path in (
        "/health", "/ready", "/metrics?test=1", "/metrics/", "/%6Detrics",
        "/api/../metrics", "/api/metrics", "/.env", "/.git/config",
        "/tests/run.cjs", "/data/catalog.json", "/src/backend/Cargo.toml",
    ):
        status, _, body = public("GET", path)
        assert status == 404 and b"stadtconnect_http_" not in body, path

    # Synthetische Marker testen alle üblichen Stellen für sensible Request-Daten.
    password = "synthetic-body-password"
    email = "synthetic-person@example.invalid"
    token = "synthetic-bearer-token"
    forged_id = "synthetic-client-request-id"
    cookie = "synthetic-cookie-value"
    query = "synthetic-query-value"
    path_prefix = "synthetic-dynamic-id"
    url = "postgresql://synthetic-user:synthetic-url-password@localhost/synthetic-db"
    headers = {"Authorization": f"Bearer {token}", "Cookie": f"session={cookie}",
               "Content-Type": "application/json", "X-Request-ID": forged_id}
    payload = json.dumps({"password": password, "email": email, "connection": url})
    private = (password, email, token, forged_id, cookie, query, path_prefix, url,
               os.environ["POSTGRES_PASSWORD"], "postgres://", "postgresql://")
    catalog = f"/api/places?email={email}&test={query}"
    tracked = {}
    before, _ = scrape()
    success = tracked_request(tracked, 200, "GET", catalog, "/api/places", headers=headers, body=payload)
    assert len(json.loads(success)) == 25
    tracked_request(tracked, 405, "POST", catalog, "/api/places", headers=headers, body=payload)
    for index in range(12):
        tracked_request(tracked, 404, "GET", f"/api/{path_prefix}-{index}", "unmatched", headers=headers)

    healthy, healthy_text = scrape()
    assert delta(before, healthy, "requests_total", method="GET", route="/api/places", status="200") == 1
    assert delta(before, healthy, "requests_total", method="GET", route="unmatched", status="404") == 12
    assert delta(before, healthy, "errors_total", method="POST", route="/api/places", status_class="4xx") == 1
    assert delta(before, healthy, "request_duration_seconds_count", method="GET", route="/api/places") == 1
    assert delta(before, healthy, "request_duration_seconds_sum", method="GET", route="/api/places") > 0
    assert delta(before, healthy, "requests_total", method="GET", route="/metrics", status="200") == 1

    paused = compose("pause", "postgres")
    assert paused.returncode == 0, "Could not pause the ephemeral test database"
    try:
        wait_for_health("unhealthy")
        assert json.loads(internal("/health", 200).stdout) == {"status": "ok"}
        internal("/ready", 503)
        failure = tracked_request(tracked, 503, "GET", catalog, "/api/places", headers=headers, body=payload)
        assert json.loads(failure) == {"error": "places_unavailable"}
        failed, failed_text = scrape()
        assert delta(healthy, failed, "requests_total", method="GET", route="/api/places", status="503") == 1
        assert delta(healthy, failed, "errors_total", method="GET", route="/api/places", status_class="5xx") == 1
        assert delta(healthy, failed, "errors_total", method="GET", route="/ready", status_class="5xx") >= 1
    finally:
        assert compose("unpause", "postgres").returncode == 0

    wait_for_health("healthy")
    assert json.loads(internal("/ready", 200).stdout) == {"status": "ready"}
    recovered = tracked_request(tracked, 200, "GET", catalog, "/api/places", headers=headers)
    assert json.loads(recovered) == json.loads(success)
    assert all(value not in healthy_text + failed_text for value in (*private, *tracked))

    assert compose("stop", "-t", "2", "backend").returncode == 0
    proxy_status, request_id, _ = public(
        "POST", f"/api/{path_prefix}?email={email}&test={query}",
        headers=headers, body=payload, timeout=40,
    )
    assert proxy_status in (502, 504), proxy_status
    assert request_id is None
    assert public("GET", "/index.html")[0] == 200
    check_logs(tracked, private, proxy_status)
    print("Compose-Betriebsprüfung bestanden. JSON-Logs, Request-IDs, Metriken, interne Erreichbarkeit, PostgreSQL-Wiederherstellung und Nginx-Proxyfehler geprüft.")


if __name__ == "__main__":
    ORIGIN = urlsplit(sys.argv[1])
    COMPOSE = sys.argv[2:]
    main()
