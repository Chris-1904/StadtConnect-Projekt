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

## Voraussetzungen

- Ein aktueller Webbrowser, beispielsweise Chrome, Firefox oder Edge.
- **Python 3** für den lokalen Webserver. Es sind nach dem bisherigen Projektstand keine zusätzlichen Python-Pakete erforderlich.
- Eine Internetverbindung für externe Kartenkacheln und gegebenenfalls die Aktualisierung von Ortsdaten.

## Prototyp lokal starten

### Windows

1. Dieses Repository herunterladen: Auf GitHub **Code → Download ZIP** wählen und das ZIP-Archiv vollständig entpacken (alternativ das Repository klonen).
2. Den entpackten Projektordner öffnen.
3. Die vorhandene Datei **`start-server.bat`** doppelt anklicken.
4. Im Browser **http://localhost:8000** öffnen.
5. Zum Beenden das Fenster des lokalen Webservers schließen oder im Terminal **Strg + C** drücken.

Falls das Startskript nicht ausgeführt werden kann, einen Terminal im Projektordner öffnen und Folgendes ausführen:

```powershell
py -3 -m http.server 8000
```

Falls `py` nicht vorhanden ist, stattdessen `python -m http.server 8000` verwenden.

### macOS / Linux

1. Das Repository herunterladen beziehungsweise klonen und den Projektordner öffnen.
2. Ein Terminal **im Projektordner** starten.
3. Den lokalen Webserver ausführen:

```bash
python3 -m http.server 8000
```

4. Im Browser **http://localhost:8000** öffnen.
5. Mit **Strg + C** beenden.

**Wichtig:** Die Webseite über den lokalen Webserver aufrufen und nicht nur die `index.html` per Doppelklick öffnen. Andernfalls können Browser-Sicherheitsregeln das Laden lokaler Dateien oder Daten verhindern.

Falls Port 8000 bereits belegt ist, kann im Terminal beispielsweise `8001` statt `8000` verwendet werden. In diesem Fall die Adresse **http://localhost:8001** öffnen.

## Automatisierte Tests

Mit Node.js ab Version 20, npm und Python 3 lassen sich die lokalen Prüfungen aus dem Repository-Stamm starten.

```sh
cd StadtConnect
npm ci
npm test
```

Die Projekt-README beschreibt das Setup für Chromium, die einzelnen Testgruppen und die Testausgaben. [Tests und Wartung](StadtConnect/README.md#tests-und-wartung)

## Rust-Backend lokal starten und prüfen

Das Backend aus Phase 0.2 stellt den Mannheimer Ortskatalog über PostgreSQL und Axum bereit. Für den lokalen Betrieb werden eine aktuelle stabile Rust-Toolchain mit Cargo, rustfmt und Clippy, Docker mit Compose v2 und für den ersten Abhängigkeitsbezug Zugang zu crates.io benötigt.

Die folgenden Bash-/Zsh-Befehle laufen im Repository-Stamm. Das Beispiel erzeugt beim ersten Anlegen des lokalen Datenbank-Volumes ein Passwort mit OpenSSL. Für spätere Starts mit demselben Volume das dazugehörige Passwort wieder in der Umgebung setzen. Bei einer eigenen URL müssen Sonderzeichen im Passwort URL-kodiert sein.

```sh
export POSTGRES_PASSWORD="$(openssl rand -hex 24)"
export DATABASE_URL="postgres://stadtconnect:${POSTGRES_PASSWORD}@127.0.0.1:55432/stadtconnect?sslmode=disable"
docker compose up -d --wait postgres
cargo run --locked --manifest-path src/backend/Cargo.toml -p stadtconnect-server
```

Der Backend-Start verbindet sich mit PostgreSQL, führt ausstehende Migrationen aus und ergänzt fehlende Orte aus `StadtConnect/data/catalog.json`. Ein neuer Datenbestand enthält 25 Orte. Hash und Status der angewandten Migrationen führt SQLx in `_sqlx_migrations`. Der HTTP-Listener startet nach erfolgreicher Initialisierung.

Healthcheck und Ortskatalog lassen sich in einem zweiten Terminal abrufen.

```sh
curl --fail --show-error --include http://127.0.0.1:8080/health
curl --fail --show-error http://127.0.0.1:8080/api/places
```

`GET /health` antwortet mit `200 OK` und `{"status":"ok"}`. `GET /api/places` antwortet mit einem JSON-Array in aufsteigender ID-Reihenfolge. Bei einem Datenbankausfall im laufenden Betrieb liefert der Ortsendpunkt `503` mit `{"error":"places_unavailable"}`. Der prozessbezogene Healthcheck bleibt erreichbar.

Mit `Strg+C` den Backend-Prozess beenden. Im Terminal mit den gesetzten Compose-Variablen die Datenbank stoppen. Das benannte Volume bewahrt den Datenbestand.

```sh
docker compose stop postgres
```

| Umgebungsvariable | Standardwert | Zulässige Werte |
|---|---|---|
| `DATABASE_URL` | Pflichtangabe | PostgreSQL-Verbindungs-URL für das Rust-Backend |
| `STADTCONNECT_HOST` | `127.0.0.1` | IPv4- oder IPv6-Adresse, z. B. `::1` |
| `STADTCONNECT_PORT` | `8080` | Portnummer von `1` bis `65535` |
| `POSTGRES_PASSWORD` | Pflichtangabe | Lokales PostgreSQL-Passwort für Compose |
| `POSTGRES_USER` | `stadtconnect` | Initialer Datenbankbenutzer für Compose |
| `POSTGRES_DB` | `stadtconnect` | Initiale Datenbank für Compose |
| `POSTGRES_PORT` | `55432` | An `127.0.0.1` veröffentlichter Host-Port für PostgreSQL |

Ein alternativer Compose-Port muss auch in `DATABASE_URL` stehen. Bei fehlender oder fehlerhafter Konfiguration und bei nicht erreichbarer Datenbank bricht der Backend-Start mit einer Fehlermeldung ab. Compose startet PostgreSQL, der Browser-Prototyp und das Rust-Backend werden jeweils separat gestartet.

Die folgenden Befehle prüfen den Workspace aus dem Repository-Stamm. Die gewöhnlichen Tests laufen ohne PostgreSQL. Die Startfehlerprüfung öffnet einen lokalen TCP-Socket.

```sh
cargo fmt --manifest-path src/backend/Cargo.toml --all --check
cargo check --locked --manifest-path src/backend/Cargo.toml --workspace --all-targets
cargo clippy --locked --manifest-path src/backend/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --locked --manifest-path src/backend/Cargo.toml --workspace
```

Den PostgreSQL-Integrationstest mit einem eigenen Compose-Projekt und Host-Port ausführen. Das Beispielpasswort wird einmalig für ein neues Test-Volume erzeugt.

```sh
export POSTGRES_PORT=55433
export POSTGRES_PASSWORD="$(openssl rand -hex 24)"
docker compose -p stadtconnect-phase02-test up -d --wait postgres
export STADTCONNECT_TEST_DATABASE_URL="postgres://stadtconnect:${POSTGRES_PASSWORD}@127.0.0.1:55433/stadtconnect?sslmode=disable"
cargo test --locked --manifest-path src/backend/Cargo.toml -p stadtconnect-adapters postgres_migration_seed_and_places_api -- --ignored
docker compose -p stadtconnect-phase02-test stop postgres
```

Der Test erzeugt für jeden Lauf ein eigenes Schema und entfernt es nach erfolgreicher Prüfung. Er testet die Migration, atomare Befüllung, Parallel- und Wiederholungsimporte und vergleicht die API-Antwort feldweise mit allen 25 Originaldatensätzen.

- [Aktuelle Bausteinsicht](doc/current/README.md)
- [OpenAPI-Spezifikation](doc/current/openapi.yaml)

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

