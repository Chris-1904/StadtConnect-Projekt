# StadtConnect Mannheim

**StadtConnect Mannheim** ist ein Web-Prototyp für Studierende, die gemeinsam Sport treiben, Lernpartner finden und Treffen organisieren möchten. Die Oberfläche verbindet eine interaktive Karte mit Sport- und Lerntreffen im geschlossenen Testbetrieb.

> **CA 1 – Prototyp** · Technische Hochschule Mannheim

## Funktionsumfang

- **Entdecken:** Sportflächen und Bibliotheken auf einer interaktiven Karte anzeigen, nach Kategorien und Stadtbezirken filtern sowie Ortsdetails öffnen.
- **Startgebiet:** Die drei Mannheimer Stadtbezirke **Lindenhof, Neckarau und Rheinau** (einschließlich ihrer zugehörigen Stadtteile).
- **Aktivitäten** · Sport- und Lerntreffen suchen, filtern, erstellen und an ihnen teilnehmen.
- **Mein Profil** · Ein synthetisches Hochschulkonto registrieren, anmelden und abmelden.
- **Weitere Ausbaustufen** · Gruppen, Chats, Profilbearbeitung und E-Mail-Bestätigung sind geplant.

## Entwicklungsumgebung

Verwende Docker Engine unter Linux oder Docker Desktop mit Linux-Containern unter macOS beziehungsweise Windows mit WSL 2. Dein Host-Benutzer braucht Zugriff auf diese Docker-Installation. Die Image-Definition unterstützt AMD64 und ARM64. Öffne das Repository in VS Code mit der Erweiterung Dev Containers und wähle **Dev Containers: Reopen in Container**. Unter Windows das Repository aus einem WSL-2-Workspace öffnen. Beim ersten Start baut der Editor das Entwicklungsimage und installiert die Frontend-Testabhängigkeiten mit `npm ci`. Nach Änderungen an Image-Definition oder npm-Lockdatei den Container neu bauen.

Das Image verwendet Debian 13, Rust und Cargo 1.100.1 mit rustfmt 1.11.0, Clippy 0.1.100, `llvm-tools-preview` (LLVM 23.1.5) und `cargo-llvm-cov` 0.9.3 sowie Node.js 24.22.2 mit npm 11.19.1. Python 3.13.5, Git 2.47.3, GNU Make 4.4.1, OpenSSL und die Browserbibliotheken stammen aus einem festen Debian-Paketstand. Docker CLI und der separate Docker Engine-Dienst verwenden 29.10.1 mit Compose v5.8.0 und Buildx 0.39.1. Das Image bringt außerdem das zu Playwright 1.65.2 passende Chromium und Firefox mit. Die Versionsstände lassen sich im Container prüfen.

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

Alternativ kannst du die Befehle auf dem Host ausführen. Dafür benötigst du Docker mit Compose ab v2.24.4, GNU Make, die in der Entwicklungsumgebung verwendete Rust-Toolchain mit rustfmt und Clippy, Node.js (Frontend-Mindestversion 20), npm, Python 3 und OpenSSL. Installiere die Frontend-Abhängigkeiten mit `npm --prefix StadtConnect ci`. Installiere die Playwright-Browser mit `npm --prefix StadtConnect run browser:install`. Ein vorhandenes System-Chromium wird bevorzugt, Firefox kommt von Playwright. Die Befehle beginnen im Repository-Stamm. [Frontend-Testkonfiguration](StadtConnect/README.md#tests-und-wartung)

Für Coverage auf dem Host installiere das Werkzeug mit den LLVM-Komponenten der aktiven Projekt-Toolchain.

```sh
rustup component add llvm-tools-preview
cargo install --locked cargo-llvm-cov --version 0.9.3
```

Die Alpine-Builds für den Laufzeit-Stack und den inneren Docker-Dienst beziehen Paketkorrekturen aus den zur jeweiligen Basis gehörenden Alpine-Zweigen. Für einen frischen Paketstand die Images mit `docker compose build --no-cache` beziehungsweise `docker compose -f .devcontainer/compose.yaml build --no-cache` bauen. Bei Docker-Hub-Ratelimits für die Docker-CLI- und DinD-Basisimages akzeptiert der Dev-Build `--build-arg DOCKER_REGISTRY=mirror.gcr.io`. Beide Pfade verlangen dieselben erwarteten Image-Digests.

## Vollständigen Stack lokal starten

### Einmalige Konfiguration

Bei einer Neuinstallation erzeugt `make init-env` die private lokale `.env` mit unabhängigen Zufallswerten. Bei einem Upgrade die vorhandene Konfiguration und die Zuordnung zum bisherigen Volume beibehalten.

**Upgrade von Phase 0.** Vor dem ersten S1.2-Start den bisherigen Stack anhalten und eine Sicherung der projektspezifischen Datenbank erstellen. Compose-Projektname, Volume `postgres-data` und die bisherigen `POSTGRES_DB`-, `POSTGRES_USER`- und `POSTGRES_PASSWORD`-Werte bleiben die Zuordnung zum Bestand. Ergänze die vier neuen geheimen Werte mit jeweils `openssl rand -hex 32` direkt in der privaten Konfiguration. Der vorhandene initiale Benutzer dient als Bootstrap und muss Eigentümer und Superuser der Projekt-DB sein. Danach `make build` und `make start` ausführen. `provision` übernimmt `public`, `places` und `_sqlx_migrations`. `migrate` prüft die ursprüngliche SQLx-Prüfsumme, wendet die ausstehenden Migrationen an und ergänzt gegebenenfalls fehlende Katalog-IDs. Bei einem Fehler zeigen `docker compose ps -a` und `docker compose logs provision migrate` den betroffenen Schritt. Für die Wiederholung denselben Bestand weiterverwenden.

**Upgrade von S1.2.** Projektname, Datenbankparameter und Volume beibehalten. Nach Sicherung des Bestands `make stop`, `make build` und `make start` ausführen. SQLx wendet Migrationen 4 und 5 an und prüft die vorhandene Historie. Konten, Quoten und Katalog werden übernommen. Die App-Rolle erhält die für Anmeldung und Sitzungsverwaltung benötigten Spalten- und Tabellenrechte. [Persistenz und Rechte](doc/target/s1/persistence.md#s13-umgesetzte-rechte)

| Umgebungsvariable | Standardwert | Verwendung |
|---|---|---|
| `POSTGRES_PASSWORD` | Pflichtangabe | Bootstrap-Passwort für PostgreSQL und den Provisioning-Dienst. |
| `POSTGRES_USER`, `POSTGRES_DB` | jeweils `stadtconnect` | Bootstrap-Identität und dedizierte lokale Projektdatenbank. |
| `STADTCONNECT_MIGRATOR_PASSWORD` | Pflichtangabe | Eigenes Passwort für `stadtconnect_migrator`, an Provisioning und Migration. |
| `STADTCONNECT_APP_PASSWORD` | Pflichtangabe | Eigenes Passwort für `stadtconnect_app`, an Provisioning und Backend. |
| `STADTCONNECT_RATE_LIMIT_KEY` | Pflichtangabe | 64 Hex-Zeichen, über alle Replikate identisch. Nur das Backend erhält den HMAC-Schlüssel. Bei Änderung beginnen Quoten für neue Digests. |
| `STADTCONNECT_PROXY_KEY` | Pflichtangabe | Anderer 64-stelliger Hex-Schlüssel für die interne Kommunikation von Nginx und Backend. |
| `STADTCONNECT_AUTH_MODE` | `closed-development` in Compose | Einziger Modus für die Kontofunktionen. |
| `STADTCONNECT_COOKIE_PROFILE` | `loopback-http` in Compose | Explizites lokales HTTP-Profil. Der direkte Serverstart verlangt dieses Profil bei HTTP. Für den geschlossenen HTTPS-Test `https` mit HTTPS-Origin setzen. |
| `STADTCONNECT_FRONTEND_PORT` | `8000` | Frontend-Port an IPv4-Loopback. |
| `STADTCONNECT_ORIGIN` | `http://127.0.0.1:<Frontend-Port>` | Exakte kanonische Loopback-Origin. Bei abweichendem Zugriff `localhost` bzw. den verwendeten Port explizit setzen. |
| `STADTCONNECT_UNIVERSITY_DOMAINS` | `stud.th-mannheim.de,stud.hs-mannheim.de` | Kommagetrennte Freigabeliste aus diesen beiden zugelassenen Domains. |
| `STADTCONNECT_REGISTER_CLIENTS_PER_HOUR` | `5` | Versuche je Client-IP pro festem UTC-Stundenfenster. |
| `STADTCONNECT_REGISTER_EMAILS_PER_HOUR` | `3` | Versuche je normalisierter Adresse und UTC-Stundenfenster. |
| `STADTCONNECT_REGISTER_GLOBAL_PER_MINUTE` | `30` | Globales Budget pro festem UTC-Minutenfenster. |
| `STADTCONNECT_LOGIN_GLOBAL_PER_MINUTE` | `120` | Dienstbudget für Login je UTC-Minute. |
| `STADTCONNECT_LOGIN_CLIENTS_PER_15_MINUTES` | `20` | Loginversuche je Client und 15-Minuten-Fenster. |
| `STADTCONNECT_LOGIN_EMAILS_PER_15_MINUTES` | `10` | Loginversuche je normalisierter Adresse und 15-Minuten-Fenster. |
| `STADTCONNECT_RESTORE_GLOBAL_PER_MINUTE` | `300` | Dienstbudget für Restore je UTC-Minute. |
| `STADTCONNECT_RESTORE_CLIENTS_PER_MINUTE` | `60` | Restore-Versuche je Client und UTC-Minute. |
| `STADTCONNECT_RESTORE_SESSIONS_PER_MINUTE` | `20` | Restore-Versuche mit gültigem Cookie je Sitzung und UTC-Minute. |
| `POSTGRES_TEST_PORT` | `55433` | Loopback-Port im Test-Overlay. Die automatisierten Tests verwenden dynamische Ports. |
| `STADTCONNECT_CARTO_BROWSER_KEY` | leer | Optionaler, für Browser bestimmter CARTO-Basemaps-Schlüssel für den Kartenhintergrund. |

Compose übergibt den DB-Verbindungsendpunkt als `DATABASE_URL` und die jeweils benötigten Zugangsdaten über `PGUSER`, `PGDATABASE` und `PGPASSWORD`. Die Rollen bleiben auch bei Leerzeichen im Passwort getrennt. Das Backend nutzt bei direktem Cargo-Start standardmäßig `127.0.0.1:8080`. Setze die App-Verbindung und die Pflichtwerte für den geschlossenen Auth-Modus. Bei direktem Testzugriff kann der Proxy-Schlüssel entfallen. `docker compose config --quiet` prüft die Konfiguration, ohne Geheimnisse auszugeben.

### Starten und prüfen

```sh
make init-env
make build
make start
```

Im Browser `http://127.0.0.1:8000` öffnen. Nginx liefert die Oberfläche aus und leitet `/api/` an das Backend weiter. Der Browser lädt Katalog und Treffen über die API. Der Footer zeigt die Produktversion. Der Kartenhintergrund benötigt Internet. CARTO kann bei fehlendem gültigem Schlüssel ein Wasserzeichen anzeigen. Für die lokale Vorschau ohne Wasserzeichen einen eigenen, möglichst auf den vorgesehenen Einsatz beschränkten CARTO-Browser-Schlüssel per Laufzeitvariable oder lokaler `.env` bereitstellen. Compose liefert den Schlüssel zur Laufzeit an den Browser. Das Feld ist für diesen explizit öffentlichen Schlüsseltyp vorgesehen. [CARTO-Basemaps-Schlüssel](https://carto.com/basemaps/apikey/)

```sh
curl --fail --show-error http://127.0.0.1:8000/api/places
docker compose exec -T backend wget -qO- http://127.0.0.1:8080/health
docker compose exec -T backend wget -qO- http://127.0.0.1:8080/ready
```

Ein frisch initialisiertes Volume enthält 25 reale Orte und keine Konten, Treffen oder Teilnahmen. Compose wartet auf `provision`, `migrate` und die Backend-Readiness. `/health` meldet die Liveness des HTTP-Listeners. `/ready` prüft App-Rolle, Rechte, Konto- und Sitzungsrechte sowie den vollständigen Katalog. Beide Prüfpfade sind direkt im Backend-Container erreichbar. `/api/places` liefert bei fehlender Datenbankverbindung ebenfalls `503`.

### Registrierung und Anmeldung isoliert prüfen

Der Registrierungsendpunkt ist für synthetische Konten im geschlossenen Entwicklungsbetrieb vorgesehen. Verwende für manuelle Testkonten einen separaten Stack mit flüchtiger Testdatenbank. Die folgende Shell startet und beendet nur diesen Stack. [API-Vertrag](doc/current/openapi.yaml)

```sh
(
  set -eu
  export COMPOSE_PROJECT_NAME="stadtconnect-manual-$(openssl rand -hex 8)"
  export POSTGRES_USER=stadtconnect POSTGRES_DB=stadtconnect STADTCONNECT_FRONTEND_PORT=0
  export STADTCONNECT_AUTH_MODE=closed-development STADTCONNECT_ORIGIN=http://127.0.0.1:8000
  export STADTCONNECT_COOKIE_PROFILE=loopback-http
  for variable in POSTGRES_PASSWORD STADTCONNECT_MIGRATOR_PASSWORD STADTCONNECT_APP_PASSWORD \
      STADTCONNECT_RATE_LIMIT_KEY STADTCONNECT_PROXY_KEY; do
    generated_value=$(openssl rand -hex 32)
    export "$variable=$generated_value"
  done
  isolated_compose() {
    docker compose --env-file /dev/null -f compose.yaml -f scripts/compose.ephemeral.yaml "$@"
  }
  scratch=$(mktemp -d)
  trap 'isolated_compose down --rmi local; rm -rf -- "$scratch"' EXIT
  isolated_compose up -d --wait --build
  export STADTCONNECT_ORIGIN="http://$(isolated_compose port frontend 8080)"
  isolated_compose up -d --wait --no-deps backend
  curl -si "$STADTCONNECT_ORIGIN/api/auth/register" \
    -H "Origin: $STADTCONNECT_ORIGIN" -H 'X-StadtConnect-Intent: same-origin' \
    -H 'Content-Type: application/json' --data-binary @- <<'JSON'
{"displayName":"Synthetische Testperson","email":"s13-manuell@stud.th-mannheim.de","birthDate":"2000-02-29","password":"synthetisches testpasswort"}
JSON
  auth_post() {
    curl -fsS -X POST -H "Origin: $STADTCONNECT_ORIGIN" \
      -H 'X-StadtConnect-Intent: same-origin' "$@"
  }
  auth_post "$STADTCONNECT_ORIGIN/api/auth/login" \
    -H 'Content-Type: application/json' --cookie-jar "$scratch/cookies" \
    --output "$scratch/login.json" --data-binary @- <<'JSON'
{"email":"S13-MANUELL@STUD.TH-MANNHEIM.DE","password":"synthetisches testpasswort"}
JSON
  auth_post "$STADTCONNECT_ORIGIN/api/auth/session/restore" \
    --cookie "$scratch/cookies" --output "$scratch/restore.json"
  python3 -c 'import json,sys; print("Authorization: Bearer " + json.load(open(sys.argv[1]))["accessToken"])' \
    "$scratch/restore.json" | auth_post "$STADTCONNECT_ORIGIN/api/auth/logout" --header @-
  curl -sS -o /dev/null -w 'Restore nach Logout: %{http_code}\n' -X POST \
    -H "Origin: $STADTCONNECT_ORIGIN" -H 'X-StadtConnect-Intent: same-origin' \
    --cookie "$scratch/cookies" "$STADTCONNECT_ORIGIN/api/auth/session/restore"
)
```

Die Ablaufprobe registriert eine synthetische Person, meldet sie an, fordert einen neuen Bearer an und widerruft die Sitzung mit `204`. Der anschließende Restore ergibt `401`. Die Shell hält die Auth-Antworten und das Cookie im temporären Verzeichnis und löscht es beim Ende. `make auth-e2e-tests` verwendet zusätzlich Chromium und echtes TLS mit einem temporären Loopback-Zertifikat. [Sitzungs- und Cookie-Regeln](doc/target/s1/security.md#sitzung-bearer-und-reload)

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

Die statische Vorschau zeigt Navigation und Layout. Konto, Ortsliste und Aktivitäten benötigen die Same-Origin-API des Compose-Stacks. Unter Windows startet `StadtConnect/start-server.bat` die Vorschau. Unter macOS und Linux kann sie aus dem Repository-Stamm gestartet werden.

```sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory StadtConnect
```

## Make-Befehle

| Befehl | Funktion |
|---|---|
| `make help` | Zeigt die verfügbaren Ziele. |
| `make init-env` | Erzeugt die private lokale Konfiguration für einen frischen Stack. |
| `make build` | Baut die Laufzeit-Images für Frontend, PostgreSQL, Backend und seine Init-Dienste. |
| `make start` | Startet den Entwicklungsstack im Hintergrund und wartet auf die Healthchecks. |
| `make stop` | Hält die Dienste des Entwicklungsstacks an und bewahrt die Daten. |
| `make logs` | Verfolgt die Ausgabe von Nginx, Axum und PostgreSQL bis `Ctrl+C`. |
| `make check` | Prüft Rust-Formatierung, alle Cargo-Targets und Clippy mit Warnungen als Fehler. |
| `make format` | Formatiert den Rust-Workspace mit rustfmt. |
| `make unit-tests` | Misst Core-Unit-Coverage mit 80-Prozent-Grenze und startet die regulären Cargo-, Node.js- und Python-Tests. |
| `make coverage` | Misst gezielt die Backend-Geschäftslogik und erzeugt HTML und LLVM-JSON unter `coverage/backend-unit/`. |
| `make integration-tests` | Prüft PostgreSQL-Upgrades, Neuinstallation, Rollen, Katalog, Registrierung sowie Sitzungsgrenzen, Ablauf und Widerruf in flüchtigen Datenbanken. |
| `make meetup-tests` | Gastabfragen und geschützte Treffensanlage mit isoliertem PostgreSQL und HTTP über Compose. |
| `make frontend-e2e-tests` | Prüft die S1-Oberfläche mit Chromium und Firefox, zwei Backends und einer isolierten Datenbank. |
| `make frontend-regression-tests` | Führt die gleichen Browserfälle gezielt aus. Die Release-Proben für Neuinstallation und Backup-Wiederherstellung entfallen. |
| `make auth-e2e-tests` | Prüft Login, Restore und Logout mit zwei Backends, PostgreSQL, Nginx und Chromium über Loopback-HTTP und HTTPS. |
| `make compose-e2e-tests` | Gezielter Smoke-Test für Browser, Proxy, Registrierung über zwei Backends und DB-Wiederanlauf. |
| `make e2e-tests` | Führt die lokalen Playwright-Tests aus und prüft Browser, Logs, Metriken und Healthchecks am Compose-Stack. |
| `make test` | Führt `make check`, Unit-Tests einschließlich Coverage, Integrationstests sowie Browser- und Stack-Tests aus. Ein fehlgeschlagener Schritt ergibt einen von null verschiedenen Exit-Code. |

Die Docker-Testziele erzeugen jeweils einen eigenen Compose-Projektnamen und ein zufälliges Testpasswort. Sie benutzen freie Loopback-Ports und halten die Testdatenbank im Arbeitsspeicher. Nach dem Lauf entfernen sie die Container, Netzwerke und lokal gebauten Image-Tags des Testprojekts. Sie verwenden keine Entwicklungszugangsdaten und löschen keine Docker-Volumes. Für den Compose-Smoke-Test laufen Nginx, Axum und PostgreSQL vollständig. Playwright öffnet Karte und Ortsdetails und ruft die 25 realen Orte über `/api/places` unter derselben Origin ab. Die externen Kartenbilder werden durch Testbilder ersetzt. Die anschließende Betriebsprüfung korreliert HTTP-Antworten und JSON-Logs, prüft Metrikänderungen und pausiert ausschließlich die flüchtige PostgreSQL-Testinstanz, um Ausfall und Wiederherstellung zu prüfen.

Öffne für den Coverage-Bericht `coverage/backend-unit/html/index.html`. Der maschinenlesbare Bericht liegt unter `coverage/backend-unit/llvm-cov.json`. Die Quote zählt ausführbare Zeilen aus den Bibliotheks-Unit-Tests des gesamten produktiven Core. Der Testplan beschreibt den Messbereich, ordnet jede Anforderung den Prüfungen zu und verlinkt die Code-Review-Checkliste. [Testpläne und Qualitätssicherung](testing/README.md)

Die optionalen Tests gegen externe Live-Dienste laufen separat mit `npm --prefix StadtConnect run test:live`. Für die CARTO-Tests muss `STADTCONNECT_CARTO_BROWSER_KEY` im Prozessumfeld gesetzt sein. Testausgaben und Coverage-Berichte sind von Git ausgeschlossen. `make deploy` und `make update` gehören zu späteren Auslieferungsaufgaben. [Bekannte Fehler](testing/known-issues.md)

[Codex-Arbeitsanweisungen](AGENTS.md) · [Ist-Architektur](doc/current/README.md) · [OpenAPI-Spezifikation](doc/current/openapi.yaml) · [arc42-Zielarchitektur](doc/target/README.md) · [Technische Abnahme Phase 0.7](testing/phase-0.7-abnahme.md)

## Lokales Release-Paket

`make release` benötigt Python ab 3.11 und die lokalen Testwerkzeuge. Der Befehl prüft die Produktversion gegen Cargo, npm, HTML und [Changelog](CHANGELOG.md). Bei einem sauberen Arbeitsbaum baut er drei lokale Laufzeit-Images und führt `make test` einmal aus. Die Compose-Tests verwenden genau diese Images. Für eine Prüfung vor dem Commit dient `make release RELEASE_CANDIDATE=1`. Das Manifest kennzeichnet Änderungen anhand von Basis-Commit, Git-Status und SHA-256 des Quellstands.

Unter `release-artifacts/` stehen nach Erfolg die Images als Docker-Archiv, die Compose-Dateien, der Changelog, das Testprotokoll, die Coverage und das Manifest mit Image-IDs und Prüfsummen. Das Manifest entsteht erst nach erfolgreichen Prüfungen. Die Produktversion `0.2.0` und die API-Vertragsversion `0.6.0` sind eigenständige Versionsreihen. [S1-Abnahmeplan](testing/s1-acceptance.md)

Für einen separaten lokalen Start aus dem Archiv die Artefaktdateien in einem eigenen Verzeichnis verwenden. Dort eine neue private `.env` mit den fünf Pflichtwerten einrichten, einen freien Loopback-Port wählen und aus dem Verzeichnis starten.

```sh
docker image load -i images.tar
docker compose -p stadtconnect-release-lokal -f compose.yaml -f compose.images.yaml up -d --wait --no-build
```

Der Stack ist für synthetische Konten im geschlossenen Betrieb vorgesehen.

## Bedienung

1. Unter **Entdecken** einen Stadtbezirk oder eine Ortskategorie auswählen.
2. Auf einen Marker oder einen Eintrag in der Ergebnisliste klicken.
3. Unter **Ortsdetails** Informationen zu Standort und Ausstattung ansehen.
4. Unter **Mein Profil** ein synthetisches Testkonto registrieren und anmelden.
5. Über **Aktivität erstellen** ein Sport- oder Lerntreffen an einem Katalogort anlegen oder unter **Aktivitäten** teilnehmen.

## Technische Umsetzung

- Webanwendung mit **HTML, CSS und JavaScript**.
- Interaktive Karte mit **Leaflet** und Kartendaten beziehungsweise Kartenkacheln von **OpenStreetMap** und weiteren angegebenen Anbietern.
- Geografische Begrenzung der angezeigten Orte auf Lindenhof, Neckarau und Rheinau.
- Ortskatalog und Treffen über die Same-Origin-REST-API. Amtliche Bezirksgrenzen werden als statisches Asset ausgeliefert.

## Einschränkungen des Prototyps

- **Geschlossener Testbetrieb** · Bis zur E-Mail-Bestätigung und Betriebsfreigabe in S5 sind ausschließlich synthetische Konten vorgesehen.
- **Karten und Ortsdaten:** Externe Kartenkacheln benötigen Internet. Angaben zu Zugänglichkeit, Öffnungszeiten und Ausstattung sind nicht für jeden Ort vollständig verifiziert.
- **Keine Reservierung:** Ein erstelltes Treffen reserviert keinen Sportplatz oder Lernraum.

