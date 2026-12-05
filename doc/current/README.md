# Aktuelle Architektur von StadtConnect Mannheim

Der beschriebene Stand umfasst die Foundation bis Phase 0.6. Der [Soll-Ist-Abgleich](target-comparison.md) ordnet die Umsetzung den arc42-Sichten und den kommenden Slices zu.

## Ebene 1 – Systembausteine

```mermaid
flowchart LR
    Browser -->|statische Dateien| Frontend[Nginx / Frontend]
    Client[HTTP-Client] -->|REST unter /api/| Frontend
    Frontend -->|HTTP mit unverändertem /api/-Pfad| Backend[Rust-Backend]
    Backend -->|SQLx| DB[(PostgreSQL)]
    Browser -. Kacheln im Normalbetrieb .-> Carto[CARTO]
    Browser -. manueller Demo-Abruf .-> Overpass[Overpass]
```

Seit Phase 0.3 startet Docker Compose alle drei Systembausteine. Nginx stellt die REST API und den Browser-Prototyp unter derselben Origin bereit. Der Prototyp unter `StadtConnect/` nutzt seine lokalen Daten und Demo-Funktionen. Das Rust-Backend stellt den geprüften Ortskatalog für FR-14 und damit die Auswahlgrundlage für FR-07 im ersten geplanten Vertical Slice bereit. [Anforderungen](../../requirements/functional-requirements.md) · [Slice-Plan](../../plan/slices.md) · [OpenAPI-Vertrag](openapi.yaml)

## Ebene 2 – Frontend- und Backend-Bausteine

| Frontend-Baustein | Verantwortung |
|---|---|
| Nginx | Liefert das statische Webverzeichnis aus. Verwendet Docker-DNS für den Backend-Dienst, leitet `/api/` mitsamt Präfix weiter und beantwortet `/metrics` mit `404`. |
| Browser-Prototyp | `index.html`, `styles.css` und `app.js` bilden Navigation, Oberfläche und lokale Demo-Abläufe. |
| Karte und Ortsdaten | `geo.js`, `place-info.js`, `place-data.js` und `data/catalog.js` liefern Geometrie, Ortsinformationen und Katalogdaten. Leaflet, MarkerCluster und die in der Oberfläche verlinkten Quellenangaben werden lokal ausgeliefert. |
| Datenpflege | Die Skripte unter `StadtConnect/scripts/` erzeugen und prüfen Katalog- und Zusatzdaten außerhalb des laufenden Compose-Stacks. |

```mermaid
flowchart LR
    Server[server] --> HTTP[adapters::http]
    Server --> Application[core::application / ListCatalogPlaces]
    Server --> Postgres[adapters::postgres]
    HTTP --> In[core::ports / ListPlaces]
    Postgres -->|implementiert| Out[core::ports / PlaceRepository]
    Application -. implementiert .-> In
    Application --> Out
    In --> Domain[core::domain / Place und Katalogregel]
    Out --> Domain
    Application --> Domain
    Postgres --> Domain
    Postgres --> DB[(PostgreSQL)]
```

| Baustein | Verantwortung |
|---|---|
| `server` | Initialisiert das JSON-Logging, liest die Umgebung, verbindet sich mit PostgreSQL, initialisiert die Datenbank und verdrahtet Adapter und Anwendungsfall. |
| `adapters::http` | Setzt den REST-Vertrag mit Axum um, bildet Fachobjekte auf JSON-Antworten ab und übersetzt Fehler in HTTP-Statuscodes. Stellt Liveness, Readiness und Metriken bereit. Die Middleware vergibt Request-IDs und erfasst HTTP-Ereignisse. |
| `core::ports` | Definiert den eingehenden Port `ListPlaces`, den ausgehenden Leseport `PlaceRepository` und die Fehlerarten des Lesezugriffs. |
| `core::application` | Der Anwendungsfall `ListCatalogPlaces` liest den Katalog über den Repository-Port. |
| `core::domain` | Modelliert Ortsidentität, Lage, Kategorien und Herkunft mit `Place` und `PlaceSource`. Quellenabhängige Geometrien und Detailfelder behalten ihre JSON-Struktur. Die Regel für die Erstbefüllung verlangt 25 reale Orte mit eindeutigen IDs. |
| `adapters::postgres` | Verwaltet SQLx-Pool, Schema und Initialimport. Der Adapter prüft das JSON-Format, wendet die fachliche Katalogregel an und persistiert den validierten Bestand. Beim Lesen übersetzt er Datenbankzeilen in das Fachmodell. |

Crate-Abhängigkeiten führen von `server` zu `adapters` und `core` sowie von `adapters` zu `core`. Der Core verwendet Chrono und die JSON-Datenstrukturen von Serde JSON. Axum und SQLx liegen im Adapter-Crate. [arc42-Bausteinsicht](../target/05-building-block-view.md)

## HTTP-Vertrag und Erreichbarkeit

| Axum-Pfad | Methoden | Status laut Router und OpenAPI | Zugriff im lokalen Stack |
|---|---|---|---|
| `/api/places` | GET, HEAD | `200`, `500`, `503` | Über Nginx und direkt im Backend-Netz. |
| `/health` | GET, HEAD | `200` | Direkt im Backend-Netz. |
| `/ready` | GET, HEAD | `200`, `503` | Direkt im Backend-Netz. |
| `/metrics` | GET, HEAD | `200`, `500` bei Exportfehler | Direkt im Backend-Netz. Nginx beantwortet den öffentlichen Pfad mit `404`. |

Axum übernimmt `HEAD` aus den registrierten `GET`-Routen und entfernt den Antwortkörper. Die Middleware setzt bei allen Axum-Antworten die `X-Request-ID` einschließlich der allgemeinen `404`- und `405`-Antworten. Ein Nginx-eigenes `502` oder `504` bei einem Proxyfehler entsteht vor der Backend-Verarbeitung und hat entsprechend keine vom Backend erzeugte Request-ID. Die [OpenAPI-Datei](openapi.yaml) beschreibt den Vertrag der registrierten Axum-Operationen. Die bestehenden Router- und Stack-Tests prüfen die erwarteten Antworten und Medienformate.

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

### Betriebsfehler am Nginx-Proxy

`access_log off` und `error_log /dev/null` gelten im virtuellen Server. Fehler in der HTTP-Verarbeitung wie nicht erreichbare Upstreams oder Upstream-Zeitüberschreitungen verlieren dort ihre Diagnosemeldung. Die Backend-Telemetrie sieht eine solche Anfrage nur, wenn sie Axum erreicht. Globale Nginx-, Entrypoint- und Startmeldungen können über die Basiskonfiguration weiterhin im Containerlog erscheinen. Eine höhere Log-Stufe allein entfernt keine Anfrageinformationen aus einer Fehlermeldung. [NGINX-Kontext und Vererbung](https://nginx.org/en/docs/ngx_core_module.html#error_log)

Im isolierten Compose-Stack bestand `nginx -t`. Nach dem Stoppen von Axum antwortete Nginx für `/api/places` mit `504`, ohne Backend-Request-ID und ohne Upstream-Fehlereintrag. Die synthetische Query des Testaufrufs erschien ebenfalls nicht im Frontend-Containerlog.

Eine spätere datensparsame Lösung kann ein bedingtes strukturiertes Access-Log für Proxy-`5xx` mit festem Dienstkürzel, Antwort- und Upstream-Status sowie Laufzeiten verwenden. Synthetische Prüfungen am Proxy können Upstream-Ausfälle zusätzlich feststellen und von `/ready`-Fehlern unterscheiden. Für Detaildiagnosen wäre ein separater Sanitizer nötig, der feste Fehlerklassen ausgibt und rohe Meldungen vor jeder Speicherung verwirft. Pfad, Query, Client-IP, Host, Header und Nutzdaten müssen bei jeder Variante außerhalb der dauerhaften Logs bleiben. Vor Freigabe mit Testwerten in Anfragen und simulierten Proxyfehlern prüfen. Die bestehende Nginx-Konfiguration gilt in Phase 0.6 weiter. [NGINX-Protokollformate und Filter](https://nginx.org/en/docs/http/ngx_http_log_module.html)

Die manuelle Probe vom Repository-Stamm nutzt eine flüchtige Datenbank und beendet ihr eigenes Testprojekt. Der erste HTTP-Aufruf liefert `200` mit Request-ID. Der zweite liefert einen Proxyfehler ohne Request-ID. Das Containerlog zeigt, welche Nginx-Ereignisse sichtbar bleiben.

```sh
(
  set -eu
  POSTGRES_PASSWORD=$(openssl rand -hex 24)
  export POSTGRES_PASSWORD STADTCONNECT_FRONTEND_PORT=0
  project="stadtconnect-proxy-check-$(openssl rand -hex 4)"
  compose() {
    docker compose --env-file /dev/null --project-name "$project" \
      -f compose.yaml -f scripts/compose.ephemeral.yaml "$@"
  }
  trap 'compose down --rmi local' 0
  compose up -d --build --wait
  compose exec -T frontend nginx -t
  origin="http://$(compose port frontend 8080)"
  curl -fsS -D - -o /dev/null "$origin/api/places"
  compose stop backend
  curl -sS -D - -o /dev/null "$origin/api/places?probe=synthetic-proxy-check"
  compose logs frontend
)
```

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

Seit Phase 0.6 enthält der Dev-Container `cargo-llvm-cov` und die passenden LLVM-Werkzeuge der Rust-Toolchain. `make unit-tests` misst die Zeilenabdeckung mit den isolierten Bibliotheks-Unit-Tests des Core und verlangt mindestens 80 Prozent. `make test` führt auch die statischen Prüfungen aus. Der FR-Testplan und die Review-Checkliste ergänzen die Arbeitsanweisungen. Release, Deployment und Update bleiben Aufgaben späterer Phasen. [Testpläne](../../testing/README.md) · [Codex-Arbeitsanweisungen](../../AGENTS.md)
