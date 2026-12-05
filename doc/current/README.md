# Aktuelle Architektur von StadtConnect Mannheim

## Ebene 1 – Systembausteine

```mermaid
flowchart LR
    Browser -->|HTML, CSS, JS| Frontend[Nginx / Frontend]
    Client[HTTP-Client] -->|REST unter /api/| Frontend
    Frontend -->|HTTP mit unverändertem /api/-Pfad| Backend[Rust-Backend]
    Backend -->|SQLx| DB[(PostgreSQL)]
```

Seit Phase 0.3 startet Docker Compose alle drei Systembausteine. Nginx stellt die REST API und den Browser-Prototyp unter derselben Origin bereit. Der Prototyp unter `StadtConnect/` nutzt seine lokalen Daten und Demo-Funktionen. Das Rust-Backend stellt den geprüften Ortskatalog für FR-14 und damit die Auswahlgrundlage für FR-07 im ersten geplanten Vertical Slice bereit. [Anforderungen](../../requirements/functional-requirements.md) · [Slice-Plan](../../plan/slices.md) · [OpenAPI-Vertrag](openapi.yaml)

## Ebene 2 – Frontend- und Backend-Bausteine

| Frontend-Baustein | Verantwortung |
|---|---|
| Nginx | Liefert das statische Webverzeichnis aus. Verwendet Docker-DNS für den Backend-Dienst, leitet `/api/` mitsamt Präfix weiter und beantwortet `/metrics` mit `404`. |
| Browser-Prototyp | `index.html`, `styles.css` und `app.js` bilden Navigation, Oberfläche und lokale Demo-Abläufe. |
| Karte und Ortsdaten | `geo.js`, `place-info.js`, `place-data.js` und `data/catalog.js` liefern Geometrie, Ortsinformationen und Katalogdaten. Leaflet, MarkerCluster und die in der Oberfläche verlinkten Quellenangaben werden lokal ausgeliefert. |

```mermaid
flowchart LR
    Server[server] --> HTTP[adapters::http]
    Server --> Application
    Server --> Postgres[adapters::postgres]
    HTTP --> In[core::ports / ListPlaces]
    Postgres -->|implementiert| Out[core::ports / PlaceRepository]
    In -->|implementiert in| Application[core::application / ListCatalogPlaces]
    Application --> Out
    In --> Domain[core::domain / Place]
    Out --> Domain
    Postgres --> DB[(PostgreSQL)]
```

| Baustein | Verantwortung |
|---|---|
| `server` | Initialisiert das JSON-Logging, liest die Umgebung, verbindet sich mit PostgreSQL, initialisiert die Datenbank und verdrahtet Adapter und Anwendungsfall. |
| `adapters::http` | Setzt den REST-Vertrag mit Axum um, bildet Fachobjekte auf JSON-Antworten ab und übersetzt Fehler in HTTP-Statuscodes. Stellt Liveness, Readiness und Metriken bereit. Die Middleware vergibt Request-IDs und erfasst HTTP-Ereignisse. |
| `core::ports` | Definiert den eingehenden Port `ListPlaces`, den ausgehenden Leseport `PlaceRepository` und die Fehlerarten des Lesezugriffs. |
| `core::application` | Der Anwendungsfall `ListCatalogPlaces` liest den Katalog über den Repository-Port. |
| `core::domain` | Modelliert Ortsidentität, Lage, Kategorien und Herkunft mit `Place` und `PlaceSource`. Quellenabhängige Geometrien und Detailfelder behalten ihre JSON-Struktur. |
| `adapters::postgres` | Verwaltet SQLx-Pool, Schema und Initialimport. Der Leseadapter lädt Orte aus PostgreSQL und übersetzt Zeilen in das Fachmodell. |

Crate-Abhängigkeiten führen von `server` zu `adapters` und `core` sowie von `adapters` zu `core`. Der Core verwendet Chrono und die JSON-Datenstrukturen von Serde JSON. Axum und SQLx liegen im Adapter-Crate. [arc42-Bausteinsicht](../target/05-building-block-view.md)

## Initialisierung und Laufzeit

1. Der Composition Root liest `DATABASE_URL`, `STADTCONNECT_HOST` und `STADTCONNECT_PORT`. SQLx baut einen Pool mit bis zu fünf Verbindungen und einer Wartezeit von bis zu drei Sekunden pro Verbindungsbezug auf.
2. SQLx führt die eingebetteten, versionierten Migrationen aus `src/backend/adapters/migrations/` unter einer PostgreSQL-Advisory-Sperre aus. Die Datenbank protokolliert Version, Prüfsumme und Ergebnis in `_sqlx_migrations`. Der Initialimport liest die beim Build eingebetteten `items` aus `StadtConnect/data/catalog.json`. Er prüft Schemaversion, Anzahl, Eindeutigkeit der IDs und `real`. Ein parametriertes SQL-Statement fügt die 25 Datensätze atomar ein. Der Primärschlüssel und `ON CONFLICT (id) DO NOTHING` schützen auch bei überlappenden Starts. Bei einem erneuten Lauf bleiben vorhandene Datensätze erhalten und fehlende IDs werden ergänzt.
3. Der HTTP-Listener startet nach erfolgreicher Initialisierung. Fehlt die Verbindungs-URL oder scheitert die Initialisierung, beendet sich das Backend mit einem Fehler. Compose startet es bei einem Prozessfehler erneut. Im laufenden Betrieb liefert `GET /api/places` den sortierten Datenbankbestand mit `200`, bei Verbindungsverlust oder Zeitüberschreitung `503` und bei anderen Lesefehlern `500`. `HEAD /api/places` liefert denselben Status ohne Antwortkörper.
4. `GET /health` liefert `200` mit `{"status":"ok"}`, solange der HTTP-Listener antwortet. `GET /ready` führt `SELECT 1` über denselben Pool wie der Ortsendpunkt aus. Die Abfrage hat einschließlich Verbindungsbezug ein Zeitlimit von drei Sekunden. Sie liefert `200` mit `{"status":"ready"}` oder `503` mit `{"status":"not_ready"}`. `HEAD` liefert jeweils den Status ohne Antwortkörper.

## HTTP-Logging und Metriken

Der Server richtet `tracing-subscriber` vor dem Einlesen der Konfiguration ein. JSON-Ereignisse enthalten `timestamp`, `level`, `target` und `fields`. Startmeldungen und HTTP-Ereignisse gehen auf stdout, Startfehler auf stderr. Die Freigabeliste des Subscribers erfasst nur den Composition Root und die HTTP-Middleware. Startfehler verwenden feste Texte. Der HTTP-Adapter protokolliert nach Erstellung der Antwort `method`, `route`, `status`, `duration_ms` und `request_id`. Die Dauer stammt aus einer monotonen Uhr und endet vor der Übertragung des Antwortkörpers.

Die Middleware erzeugt für jede Axum-Anfrage eine UUID v4. Sie ersetzt einen etwaigen `X-Request-ID`-Request-Header und setzt dieselbe ID im Antwort-Header und im Log. Das gilt auch für `404`, `405` und `5xx` aus dem Backend. Die API verwendet registrierte Axum-Routenvorlagen, etwa `/api/places` oder künftig `/api/places/{id}`, und den festen Wert `unmatched` bei fehlendem Match. Standardmethoden haben feste Werte. Erweiterungsmethoden werden als `OTHER` erfasst. Query-Strings, rohe URLs, Headerwerte aus Client-Anfragen, IP-Adressen und Inhalte von Request und Response werden nicht erfasst. Nginx deaktiviert das Access-Log und verwirft Server-Fehlerlogs, weil die Standardformate vollständige Request-Zeilen und Client-IP-Adressen enthalten können.

`GET /metrics` liefert das Prometheus-Textformat `text/plain; version=0.0.4`. `HEAD` liefert denselben Status ohne Antwortkörper. Die Registry lebt im Backend-Prozess, und ein Prozessneustart setzt die Werte zurück.

| Metrik | Typ | Labels | Bedeutung |
|---|---|---|---|
| `stadtconnect_http_requests_total` | Counter | `method`, `route`, `status` | Abgeschlossene Backend-Anfragen nach HTTP-Statuscode. |
| `stadtconnect_http_request_duration_seconds` | Histogramm | `method`, `route` | Dauer bis zur Erstellung der Antwort mit `_bucket`, `_sum` und `_count`. Die endlichen Grenzen liegen zwischen 5 ms und 5 s, einschließlich 3 s für das Datenbank-Zeitlimit. |
| `stadtconnect_http_errors_total` | Counter | `method`, `route`, `status_class` | Fehlerantworten der Klassen `4xx` und `5xx`. |

Messreihen entstehen bei der ersten Beobachtung. IDs und andere Werte aus Anfragen bleiben aus den Labels ausgeschlossen. Healthchecks und Scrapes werden wie andere Backend-Anfragen gezählt. Der aktuelle Scrape erscheint ab dem nächsten Abruf, weil die Middleware erst nach Erstellung seiner Antwort zählt. Nginx-Antworten entstehen außerhalb der Backend-Messung.

## Datenbankschema

| Feld in `places` | PostgreSQL-Typ | Regel |
|---|---|---|
| `id` | `text` | Nicht leerer Primärschlüssel mit der ursprünglichen Orts-ID |
| `name`, `district`, `subdistrict` | `text` | Pflichtangaben mit mindestens einem Zeichen außer Leerzeichen |
| `categories` | `text[]` | Mindestens ein Eintrag, keine Nullwerte oder leeren Einträge |
| `lat`, `lon` | `double precision` | Pflichtangaben in −90 bis 90 bzw. −180 bis 180 |
| `geometry` | `jsonb` | GeoJSON-Objekt mit Typ `Point`, `Polygon` oder `MultiPolygon` und Koordinatenarray |
| `source_kind`, `source_label`, `source_url` | `text` | Pflichtangaben mit mindestens einem Zeichen außer Leerzeichen |
| `source_feature_id` | `text` | Optionale Original-ID der Quelle |
| `source_retrieved_at` | `timestamptz` | Verpflichtender, endlicher Abrufzeitpunkt. Die API gibt ihn in UTC aus. |
| `real` | `boolean` | Pflichtangabe mit Wert `true` |
| `details` | `jsonb` | Objekt mit Adresse, Zugang, Bestätigungsstatus, Positionierungsmethode, Website und `info` sowie vorhandenen Zusatzfeldern wie Ausstattung oder weiteren Quellen. Die Namen der strukturierten Spalten sind ausgeschlossen. |

Der Import übernimmt die Ortsdaten feldgetreu. Fehlende optionale Felder bleiben ausgelassen. Leere Texte, Zusatzquellen und der Status unbekannter Öffnungszeiten bleiben erhalten. Grenzen, Kartenmetadaten und Bezugsangaben auf Katalogebene bleiben in der Katalogdatei.

## Lokale Verteilung

```mermaid
flowchart LR
    Host[Browser oder curl] -->|127.0.0.1:8000| F[frontend / Nginx :8080]
    F -->|proxy / HTTP :8080| B[backend / Axum :8080]
    B -->|data / TCP :5432| P[(postgres / PostgreSQL 17)]
    P --- V[(postgres-data)]
```

`proxy` verbindet Nginx und Axum. Das interne Netzwerk `data` verbindet Axum und PostgreSQL. Die Standardkonfiguration veröffentlicht den Frontend-Port auf der Loopback-Adresse. Der Backend-Port ist für Compose-Dienste erreichbar und besitzt keine Host-Portfreigabe. Interne Clients rufen `http://backend:8080/metrics` direkt auf. PostgreSQL behält das Volume `postgres-data` an `/var/lib/postgresql/data`. Das Test-Overlay nutzt zusätzlich `test-access`, damit die Integrationstests PostgreSQL über einen separaten Loopback-Port erreichen.

| Dienst | Docker-Healthcheck | Startbedingung |
|---|---|---|
| `postgres` | Authentifizierte TCP-Abfrage `SELECT 1` in der konfigurierten Datenbank | – |
| `backend` | `GET /ready` im Container | PostgreSQL ist `healthy` |
| `frontend` | `GET /index.html` im Container | Backend ist `healthy` |

Die Startbedingungen gelten beim Start durch Compose. Bei einem späteren Datenbankausfall bleibt Nginx verfügbar, und der Backend-Healthcheck schlägt bis zur Wiederherstellung fehl. Nginx und Axum laufen unprivilegiert mit schreibgeschütztem Root-Dateisystem. Nginx verwendet `/tmp` als flüchtigen Speicher. Docker leitet Stoppsignale über seinen Init-Prozess an Axum weiter. Der PostgreSQL-Entrypoint richtet bei Bedarf die Dateirechte ein und startet den Datenbankserver als Benutzer `postgres`. [Lokaler Betrieb](../../README.md#vollständigen-stack-lokal-starten) · [arc42-Verteilungssicht](../target/07-deployment-view.md)

## Entwicklungswerkzeuge und Testpfade

Seit Phase 0.4 definiert `.devcontainer/` die gemeinsame Toolchain auf Debian 13 für AMD64 und ARM64. Der Workspace läuft als `vscode`. Er greift über einen Unix-Socket mit Gruppenberechtigung auf seinen eigenen privilegierten Docker-Dienst zu. Beide Container teilen den Netzwerk-Namespace, damit Tests und Portweiterleitung die Loopback-Ports des inneren Compose-Stacks erreichen. Der Docker-Dienst speichert seinen Zustand in einem eigenen Volume. Die Entwicklungsumgebung verwendet keinen Host-Docker-Socket und kein TCP für die Docker-API. [Einrichtung und Berechtigungen](../../README.md#entwicklungsumgebung)

Das Makefile ruft die bestehenden Cargo-, npm- und Compose-Befehle auf. `make integration-tests` ergänzt den PostgreSQL-Stack um das Test-Overlay für den Loopback-Zugriff. `make e2e-tests` führt die vorhandenen lokalen Playwright-Tests aus und prüft anschließend den vollständigen Stack über Nginx. Der Smoke-Test lädt den Browser-Prototyp und ruft `/api/places` separat über dieselbe Origin ab. Die Betriebsprüfung vergleicht Metriken vor und nach HTTP-Anfragen, korreliert Request-IDs mit den JSON-Logs und prüft mit synthetischen Testwerten die Vertraulichkeit von Anfrageinhalten. Sie pausiert die Testdatenbank und prüft Liveness, Readiness, Fehlerzähler und Wiederherstellung. Beide Docker-Testläufe verwenden pro Lauf ein eigenes Compose-Projekt, einen dynamischen Loopback-Port und eine PostgreSQL-Datenbank im Arbeitsspeicher. [Make-Befehle](../../README.md#make-befehle)

`AGENTS.md` bindet Codex an Architektur, API-Vertrag, Produktivdaten und die Slice-Planung. Sie definiert den erwarteten Test- und Review-Nachweis. Coverage-Messung, Release, Deployment und Update sind für spätere Phasen vorgesehen. [Codex-Arbeitsanweisungen](../../AGENTS.md)
