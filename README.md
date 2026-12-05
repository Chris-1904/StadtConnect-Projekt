# StadtConnect Mannheim

**StadtConnect Mannheim** ist ein Web-Prototyp für Studierende, die gemeinsam Sport treiben, Lernpartner finden und Treffen organisieren möchten. Die Anwendung verbindet eine interaktive Karte mit Aktivitäten, Gruppen und Chats.

> **CA 1 – Prototyp** · Technische Hochschule Mannheim

## Funktionsumfang

- **Entdecken:** Sportflächen und Bibliotheken auf einer interaktiven Karte anzeigen, nach Kategorien und Stadtbezirken filtern sowie Ortsdetails öffnen.
- **Startgebiet:** Die drei Mannheimer Stadtbezirke **Lindenhof, Neckarau und Rheinau** (einschließlich ihrer zugehörigen Stadtteile).
- **Aktivitäten:** Sport- und Lerntreffen erstellen und Teilnahmen im Demo-Modus verwalten.
- **Gruppen:** Gruppen beitreten oder verlassen und wiederkehrende Treffen organisieren.
- **Chats:** Absprachen, z. B. zu Treffpunkt, Uhrzeit und mitzubringender Ausstattung, im Demo-Modus simulieren.
- **Profil:** Eigene Aktivitäten und Gruppen einsehen sowie Demo-Daten verwalten.

## Entwicklungsumgebung

Verwende Docker Engine unter Linux oder Docker Desktop mit Linux-Containern unter macOS beziehungsweise Windows mit WSL 2. Dein Host-Benutzer braucht Zugriff auf diese Docker-Installation. Die Image-Definition unterstützt AMD64 und ARM64. Öffne das Repository in VS Code mit der Erweiterung Dev Containers und wähle **Dev Containers: Reopen in Container**. Unter Windows das Repository aus einem WSL-2-Workspace öffnen. Beim ersten Start baut der Editor das Entwicklungsimage und installiert die Frontend-Testabhängigkeiten mit `npm ci`. Nach Änderungen an Image-Definition oder npm-Lockdatei den Container neu bauen.

Das Image verwendet Debian 13, Rust und Cargo 1.100.1 mit rustfmt 1.11.0, Clippy 0.1.100, `llvm-tools-preview` (LLVM 23.1.5) und `cargo-llvm-cov` 0.9.3 sowie Node.js 24.22.2 mit npm 11.19.1. Python 3.13.5, Git 2.47.3, GNU Make 4.4.1, OpenSSL und die Browserbibliotheken stammen aus einem festen Debian-Paketstand. Docker CLI und der separate Docker Engine-Dienst verwenden 29.10.1 mit Compose v5.8.0 und Buildx 0.39.1. Das Image bringt außerdem das zu Playwright 1.65.2 passende Chromium mit. Die Versionsstände lassen sich im Container prüfen.

```sh
rustc --version
cargo --version
rustfmt --version
cargo clippy --version
cargo llvm-cov --version
rustc -Vv
rustup component list --installed
node --version
npm --version
python3 --version
git --version
make --version
docker version
docker compose version
```

Der Editor verbindet sich als Benutzer `vscode`. Die Gruppe `docker-access` (GID 29999) erhält über einen gemeinsamen Unix-Socket vollständigen Zugriff auf den **Docker-Dienst dieses Dev-Containers**. Dieser Dienst läuft privilegiert, damit er eigene Container starten kann. Das Privileg erweitert seinen Zugriff auf den Host-Kernel beziehungsweise die Docker-Desktop-VM. Verwende diese Umgebung mit vertrauenswürdigem Code und Images. Die Konfiguration bindet den Host-Docker-Socket nicht ein und veröffentlicht keine Docker-API über TCP. Docker Desktop muss privilegierte Container für diese Konfiguration zulassen. Der Workspace selbst läuft ohne privilegierten Modus. [Docker-Image und Berechtigungen](https://hub.docker.com/_/docker/)

Der Dev-Container und sein Docker-Dienst teilen sich den Netzwerk-Namespace. Compose-Ports bleiben an dessen Loopback gebunden. Der Editor leitet Port 8000 an den lokalen Browser weiter. Wenn du `STADTCONNECT_FRONTEND_PORT` änderst, leite den gewählten Port im Editor manuell weiter. Docker 29 verwendet hier weiter den klassischen Image-Store im separaten Dev-Container-Volume `docker-state`. Dort liegen die Images und benannten Datenbank-Volumes des inneren Dienstes. Derselbe Compose-Projektname auf dem Host und im Dev-Container bezeichnet zwei getrennte Umgebungen. Für bestehende Volumes die dazugehörigen Zugangsdaten beibehalten.

Alternativ kannst du die Befehle auf dem Host ausführen. Dafür benötigst du Docker mit Compose ab v2.24.4, GNU Make, die in der Entwicklungsumgebung verwendete Rust-Toolchain mit rustfmt und Clippy, Node.js (Frontend-Mindestversion 20), npm, Python 3 und OpenSSL. Installiere die Frontend-Abhängigkeiten mit `npm --prefix StadtConnect ci`. Bei fehlendem System-Chromium installiere den Browser mit `npm --prefix StadtConnect run browser:install`. Die Befehle beginnen im Repository-Stamm. [Frontend-Testkonfiguration](StadtConnect/README.md#tests-und-wartung)

Für Coverage auf dem Host installiere das Werkzeug mit den LLVM-Komponenten der aktiven Projekt-Toolchain.

```sh
rustup component add llvm-tools-preview
cargo install --locked cargo-llvm-cov --version 0.9.3
```

Die Alpine-Builds für den Laufzeit-Stack und den inneren Docker-Dienst beziehen Paketkorrekturen aus den zur jeweiligen Basis gehörenden Alpine-Zweigen. Für einen frischen Paketstand die Images mit `docker compose build --no-cache` beziehungsweise `docker compose -f .devcontainer/compose.yaml build --no-cache` bauen. Bei Docker-Hub-Ratelimits für die Docker-CLI- und DinD-Basisimages akzeptiert der Dev-Build `--build-arg DOCKER_REGISTRY=mirror.gcr.io`. Beide Pfade verlangen dieselben erwarteten Image-Digests.

## Vollständigen Stack lokal starten

### Einmalige Konfiguration

Die Werte in `.env.example` dokumentieren die lokale Konfiguration. Für ein neues Datenbank-Volume eine private `.env` mit einem zufälligen Passwort anlegen. Der Befehl bricht ab, wenn die Datei bereits existiert.

```sh
(
  password="$(openssl rand -hex 24)" || exit 1
  umask 077
  set -C
  printf 'POSTGRES_PASSWORD=%s\n' "$password" > .env
)
```

Bei einem vorhandenen PostgreSQL-Volume aus Phase 0.2 die zugehörigen Werte für Passwort, Benutzer und Datenbank in `.env` übernehmen. Auf einem bestehenden Volume ändert PostgreSQL diese Werte beim Neustart nicht. Die Datei ist von Git und vom Docker-Build ausgeschlossen. Compose übergibt die Zugangsdaten ausschließlich zur Laufzeit.

| Umgebungsvariable | Standardwert | Verwendung |
|---|---|---|
| `POSTGRES_PASSWORD` | Pflichtangabe | Passwort des lokalen PostgreSQL-Benutzers |
| `POSTGRES_USER` | `stadtconnect` | Initialer PostgreSQL-Benutzer und Benutzer für den Backend-Zugriff |
| `POSTGRES_DB` | `stadtconnect` | Initiale Datenbank und Datenbank für den Backend-Zugriff |
| `STADTCONNECT_FRONTEND_PORT` | `8000` | Host-Port an `127.0.0.1`; bei Konflikt z. B. auf `8001` setzen |
| `POSTGRES_TEST_PORT` | `55433` | Loopback-Port beim manuellen Start mit `compose.test.yaml`. `make integration-tests` weist einen freien Port dynamisch zu. |
| `STADTCONNECT_CARTO_BROWSER_KEY` | leer | Optionaler, für Browser bestimmter CARTO-Basemaps-Schlüssel für den Demo-Kartenhintergrund. |

Im Backend-Container stehen der Verbindungsendpunkt in `DATABASE_URL` und die Zugangsdaten in `PGUSER`, `PGDATABASE` und `PGPASSWORD`. Damit entfällt die URL-Kodierung des Compose-Passworts. `STADTCONNECT_HOST` und `STADTCONNECT_PORT` sind für Docker auf `0.0.0.0:8080` gesetzt. Beim eigenständigen Start mit Cargo gelten `127.0.0.1:8080` und eine verpflichtende `DATABASE_URL`.

### Starten und prüfen

```sh
make build
make start
make logs
```

Im Browser `http://127.0.0.1:8000` öffnen. Nginx liefert die Oberfläche aus und leitet `/api/` an das Backend weiter. Der Browser-Prototyp verwendet den mitgelieferten JavaScript-Katalog. Der Kartenhintergrund benötigt Internet. CARTO kann bei fehlendem gültigem Schlüssel ein Wasserzeichen anzeigen. Für die lokale Vorschau ohne Wasserzeichen einen eigenen, möglichst auf den vorgesehenen Einsatz beschränkten CARTO-Browser-Schlüssel per Laufzeitvariable oder lokaler `.env` bereitstellen. Compose liefert den Schlüssel zur Laufzeit an den Browser. Das Feld ist für diesen explizit öffentlichen Schlüsseltyp vorgesehen. [CARTO-Basemaps-Schlüssel](https://carto.com/basemaps/apikey/)

```sh
curl --fail --show-error http://127.0.0.1:8000/api/places
docker compose exec -T backend wget -qO- http://127.0.0.1:8080/health
docker compose exec -T backend wget -qO- http://127.0.0.1:8080/ready
```

Ein frisch initialisiertes Volume enthält 25 reale Orte. `/health` meldet die Liveness des HTTP-Listeners. `/ready` meldet `200` bei erfolgreicher Datenbankabfrage und `503` bei einem Datenbankfehler. Beide Prüfpfade sind direkt im Backend-Container erreichbar. `/api/places` liefert bei fehlender Datenbankverbindung ebenfalls `503`.

### Request-ID, Logs und Metriken prüfen

```sh
curl -fsSI http://127.0.0.1:8000/api/places
docker compose logs --no-log-prefix backend
docker compose exec -T backend wget -qO- http://127.0.0.1:8080/metrics
curl -sS -o /dev/null -w '%{http_code}\n' http://127.0.0.1:8000/metrics
```

Der erste Befehl zeigt `X-Request-ID`. Dieselbe serverseitig erzeugte UUID v4 steht im JSON-Log unter `fields.request_id`. Jede abgeschlossene Backend-Anfrage erhält einen Eintrag mit `method`, `route`, `status` und `duration_ms`. Als `route` verwendet das Backend die registrierte Routenvorlage oder `unmatched`. Startmeldungen und HTTP-Ereignisse gehen auf stdout, Startfehler als JSON auf stderr.

Der interne Endpunkt `/metrics` liefert `stadtconnect_http_requests_total`, das Histogramm `stadtconnect_http_request_duration_seconds` und `stadtconnect_http_errors_total` für `4xx` und `5xx`. Healthchecks und Scrapes fließen in die Metriken ein. Der Backend-Port ist im Standard-Compose-Stack ohne Host-Port konfiguriert. Nginx beantwortet `/metrics` mit `404`, wie der letzte Befehl zeigt. [Metrik-Labels und Datenschutz](doc/current/README.md#http-logging-und-metriken)

Nginx schreibt für `5xx` unter `/api/` einen JSON-Eintrag mit Status und Upstream-Laufzeiten. `docker compose logs --no-log-prefix frontend` zeigt auch Ausfälle, bei denen keine Antwort des Backends eingetroffen ist. [Proxy-Fehlerlogging](doc/current/README.md#betriebsfehler-am-nginx-proxy)

`make stop` hält die Container an und erhält das Volume `postgres-data`. Für den nächsten Start dieselbe `.env` und denselben Compose-Projektnamen verwenden. Für einen bewusst getrennten Entwicklungsstack kann `COMPOSE_PROJECT_NAME` gesetzt werden. Bei parallelen Stacks jeweils einen freien Frontend-Port wählen.

### Frontend ohne Compose ansehen

Für die separate statische Vorschau Python 3 verwenden. Unter Windows startet `StadtConnect/start-server.bat` die Vorschau. Unter macOS und Linux kann sie aus dem Repository-Stamm gestartet werden.

```sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory StadtConnect
```

## Make-Befehle

| Befehl | Funktion |
|---|---|
| `make help` | Zeigt die verfügbaren Ziele. |
| `make build` | Baut die Laufzeit-Images für Frontend, Backend und PostgreSQL mit `docker compose build`. |
| `make start` | Startet den Entwicklungsstack im Hintergrund und wartet auf die Healthchecks. |
| `make stop` | Hält die Dienste des Entwicklungsstacks an und bewahrt die Daten. |
| `make logs` | Verfolgt die Ausgabe von Nginx, Axum und PostgreSQL bis `Ctrl+C`. |
| `make check` | Prüft Rust-Formatierung, alle Cargo-Targets und Clippy mit Warnungen als Fehler. |
| `make format` | Formatiert den Rust-Workspace mit rustfmt. |
| `make unit-tests` | Misst Core-Unit-Coverage mit 80-Prozent-Grenze und startet die regulären Cargo-, Node.js- und Python-Tests. |
| `make coverage` | Misst gezielt die Backend-Geschäftslogik und erzeugt HTML und LLVM-JSON unter `coverage/backend-unit/`. |
| `make integration-tests` | Startet eine flüchtige PostgreSQL-Instanz und prüft Migration, Seed, Readiness und API über den bestehenden SQLx-Integrationstest. |
| `make e2e-tests` | Führt die lokalen Playwright-Tests aus und prüft Browser, Logs, Metriken und Healthchecks am Compose-Stack. |
| `make test` | Führt `make check`, Unit-Tests einschließlich Coverage, Integrationstests sowie Browser- und Stack-Tests aus. Ein fehlgeschlagener Schritt ergibt einen von null verschiedenen Exit-Code. |

Die beiden Docker-Testziele erzeugen jeweils einen eigenen Compose-Projektnamen und ein zufälliges Testpasswort. Sie benutzen freie Loopback-Ports und halten die Testdatenbank im Arbeitsspeicher. Nach dem Lauf entfernen sie die Container, Netzwerke und lokal gebauten Image-Tags des Testprojekts. Sie verwenden keine Entwicklungszugangsdaten und löschen keine Docker-Volumes. Für den Compose-Smoke-Test laufen Nginx, Axum und PostgreSQL vollständig. Playwright öffnet Karte und Ortsdetails und ruft die 25 realen Orte über `/api/places` unter derselben Origin ab. Die externen Kartenbilder werden durch Testbilder ersetzt. Die anschließende Betriebsprüfung korreliert HTTP-Antworten und JSON-Logs, prüft Metrikänderungen und pausiert ausschließlich die flüchtige PostgreSQL-Testinstanz, um Ausfall und Wiederherstellung zu prüfen.

Öffne für den Coverage-Bericht `coverage/backend-unit/html/index.html`. Der maschinenlesbare Bericht liegt unter `coverage/backend-unit/llvm-cov.json`. Die Quote zählt ausführbare Zeilen aus den Bibliotheks-Unit-Tests des gesamten produktiven Core. Der Testplan beschreibt den Messbereich, ordnet jede Anforderung den Prüfungen zu und verlinkt die Code-Review-Checkliste. [Testpläne und Qualitätssicherung](testing/README.md)

Die optionalen Tests gegen externe Live-Dienste laufen separat mit `npm --prefix StadtConnect run test:live`. Für die CARTO-Tests muss `STADTCONNECT_CARTO_BROWSER_KEY` im Prozessumfeld gesetzt sein. Testausgaben und Coverage-Berichte sind von Git ausgeschlossen. Die Ziele `release`, `deploy` und `update` folgen in späteren Phasen. [Bekannte Fehler](testing/known-issues.md)

[Codex-Arbeitsanweisungen](AGENTS.md) · [Ist-Architektur](doc/current/README.md) · [OpenAPI-Spezifikation](doc/current/openapi.yaml) · [arc42-Zielarchitektur](doc/target/README.md) · [Technische Abnahme Phase 0.7](testing/phase-0.7-abnahme.md)

## Bedienung

1. Unter **Entdecken** einen Stadtbezirk oder eine Ortskategorie auswählen.
2. Auf einen Marker oder einen Eintrag in der Ergebnisliste klicken.
3. Unter **Ortsdetails** Informationen zu Standort und Ausstattung ansehen.
4. Über **Aktivität erstellen** ein Sport- oder Lerntreffen anlegen.
5. Unter **Gruppen** und **Chats** weitere Treffen und Absprachen im Demo-Modus ausprobieren.

## Technische Umsetzung

- Webanwendung mit **HTML, CSS und JavaScript**.
- Interaktive Karte mit **Leaflet** und Kartendaten beziehungsweise Kartenkacheln von **OpenStreetMap** und weiteren angegebenen Anbietern.
- Geografische Begrenzung der angezeigten Orte auf Lindenhof, Neckarau und Rheinau.
- Ortsdatenbestand mit lokal vorgehaltenen Informationen; eine Aktualisierung externer Daten kann durch Netzwerk- oder API-Einschränkungen scheitern.

## Einschränkungen des Prototyps

- **Demo-Anwendung:** Es gibt keine produktive Benutzerverwaltung und keine echte serverseitige Synchronisierung von Gruppen, Nachrichten und Aktivitäten über verschiedene Geräte hinweg.
- **Lokale Daten:** Simulierte Aktivitäten, Chats und Profile werden nur im jeweiligen lokalen Demo-Zustand verwaltet. Ein anderes Gerät sieht diese Änderungen nicht automatisch.
- **Karten und Ortsdaten:** Externe Kartenkacheln benötigen Internet. Angaben zu Zugänglichkeit, Öffnungszeiten und Ausstattung sind nicht für jeden Ort vollständig verifiziert.
- **Keine Reservierung:** Ein erstelltes Treffen reserviert keinen Sportplatz oder Lernraum.

