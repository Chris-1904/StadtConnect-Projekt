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

## Vollständigen Stack lokal starten

Benötigt werden Docker mit Compose v2, ein Browser und für die einmalige Passworterzeugung OpenSSL. Die Befehle gelten für Bash und Zsh im Repository-Stamm. Unter Windows lassen sie sich in WSL ausführen.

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
| `POSTGRES_TEST_PORT` | `55433` | Loopback-Port der Datenbank bei Verwendung von `compose.test.yaml` |

Im Backend-Container stehen der Verbindungsendpunkt in `DATABASE_URL` und die Zugangsdaten in `PGUSER`, `PGDATABASE` und `PGPASSWORD`. Damit entfällt die URL-Kodierung des Compose-Passworts. `STADTCONNECT_HOST` und `STADTCONNECT_PORT` sind für Docker auf `0.0.0.0:8080` gesetzt. Beim eigenständigen Start mit Cargo gelten `127.0.0.1:8080` und eine verpflichtende `DATABASE_URL`.

### Starten, bauen und stoppen

```sh
docker compose config --quiet
docker compose up -d --wait
docker compose ps
```

Im Browser `http://127.0.0.1:8000` öffnen. Nginx liefert die Oberfläche aus und leitet `/api/` an das Backend weiter. Der Browser-Prototyp verwendet weiterhin den mitgelieferten JavaScript-Katalog. Kartenkacheln benötigen bei regulärer Nutzung Internet.

```sh
curl --fail --show-error http://127.0.0.1:8000/api/places
docker compose exec -T backend wget -qO- http://127.0.0.1:8080/health
docker compose exec -T backend wget -qO- http://127.0.0.1:8080/ready
```

Ein frisch initialisiertes Volume enthält 25 reale Orte. `/health` meldet die Liveness des HTTP-Listeners. `/ready` meldet `200` bei erfolgreicher Datenbankabfrage und `503` bei einem Datenbankfehler. Beide Prüfpfade sind direkt im Backend-Container erreichbar. `/api/places` liefert bei fehlender Datenbankverbindung ebenfalls `503`.

```sh
docker compose build
docker compose up -d --build --wait
docker compose logs -f frontend backend postgres
docker compose stop
docker compose down
```

`stop` hält die Container an. `down` entfernt die Container und Projektnetzwerke. Beide Befehle erhalten das benannte Volume `postgres-data`. Für den nächsten Start dieselbe `.env` und denselben Compose-Projektnamen verwenden.

### Frontend ohne Compose ansehen

Für die separate statische Vorschau Python 3 verwenden. Unter Windows startet `StadtConnect/start-server.bat` die Vorschau. Unter macOS und Linux kann sie aus dem Repository-Stamm gestartet werden.

```sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory StadtConnect
```

## Automatisierte Tests

### Rust-Workspace

Eine stabile Rust-Toolchain mit Cargo, rustfmt und Clippy installieren. Die regulären Tests benötigen keine laufende Datenbank.

```sh
cargo fmt --manifest-path src/backend/Cargo.toml --all --check
cargo check --locked --manifest-path src/backend/Cargo.toml --workspace --all-targets
cargo clippy --locked --manifest-path src/backend/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --locked --manifest-path src/backend/Cargo.toml --workspace
```

### PostgreSQL-Integration

Für einen neuen Test-Projektnamen einmalig eine eigene Passwortdatei anlegen. Bei späteren Läufen die bestehende Datei für dasselbe Test-Volume weiterverwenden.

```sh
(
  password="$(openssl rand -hex 24)" || exit 1
  umask 077
  set -C
  printf 'POSTGRES_PASSWORD=%s\n' "$password" > .env.integration
)
```

Die optionale Compose-Datei veröffentlicht PostgreSQL für den Host-Test an `127.0.0.1:55433`. Bei einem Portkonflikt `POSTGRES_TEST_PORT` und den Port in der Test-URL gemeinsam ändern.

```sh
docker compose --env-file .env.integration -p stadtconnect-integration \
  -f compose.yaml -f compose.test.yaml up -d --wait postgres

(
  . ./.env.integration
  export STADTCONNECT_TEST_DATABASE_URL="postgres://stadtconnect:${POSTGRES_PASSWORD}@127.0.0.1:55433/stadtconnect?sslmode=disable"
  cargo test --locked --manifest-path src/backend/Cargo.toml -p stadtconnect-adapters \
    postgres_migration_seed_and_places_api -- --ignored
)

docker compose --env-file .env.integration -p stadtconnect-integration \
  -f compose.yaml -f compose.test.yaml down
```

Der Integrationstest verwendet ein separates Schema. Er prüft Migrationen, atomare Befüllung, Parallel- und Wiederholungsimporte, die Readiness und alle Felder der 25 Originaldatensätze.

### Lokale Frontend-Tests

Node.js ab Version 20, npm und Python 3 installieren.

```sh
cd StadtConnect
npm ci
npm test
```

Bei Problemen mit System-Chromium `npm run browser:install` ausführen und `STADTCONNECT_CHROME` für `npm test` auf die ausführbare Datei des von Playwright installierten Chromium oder Chromium Headless Shell setzen. Die Frontend-Dokumentation beschreibt Testgruppen und Ausgaben. [Frontend-Tests und Wartung](StadtConnect/README.md#tests-und-wartung)

[Ist-Architektur](doc/current/README.md) · [OpenAPI-Spezifikation](doc/current/openapi.yaml) · [arc42-Zielarchitektur](doc/target/README.md)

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

