# Aktuelle Architektur von StadtConnect Mannheim

Der beschriebene Stand umfasst den S1-Fullstack für Produktversion 0.2.0. Der REST-Vertrag hat die eigenständige Version 0.6.0. Der [Soll-Ist-Abgleich](target-comparison.md) ordnet die Umsetzung den arc42-Sichten und den kommenden Slices zu.

## Ebene 1 – Systembausteine

```mermaid
flowchart LR
    Browser -->|statische Dateien| Frontend[Nginx / Frontend]
    Client[HTTP-Client] -->|REST unter /api/| Frontend
    Frontend -->|HTTP mit unverändertem /api/-Pfad| Backend[Rust-Backend]
    Backend -->|SQLx als App| DB[(PostgreSQL)]
    Provision[Provisioning] -->|Rollen und Ownership| DB
    Migration[Migration und Seed] -->|SQLx als Owner| DB
    Browser -. Kacheln im Normalbetrieb .-> Carto[CARTO]
```

Docker Compose startet Nginx, Rust-Backend und PostgreSQL. Die einmaligen Dienste `provision` und `migrate` bereiten die Datenbank vor. Nginx stellt Oberfläche und REST-API unter derselben Origin bereit. Der Browser lädt Ortskatalog, Kontozustand, Treffen und Teilnahmeauskunft über die API. CARTO verwendet bei Bedarf einen separat konfigurierten Browser-Schlüssel aus dem Laufzeit-Asset `/map-config.js`. Das Rust-Backend stellt den Katalog für FR-14 und die Registrierungs-API für FR-18 und die Sitzungs-API für FR-19 im geschlossenen Betrieb bereit. [Anforderungen](../../requirements/functional-requirements.md) · [Slice-Plan](../../plan/slices.md) · [OpenAPI-Vertrag](openapi.yaml)

## Ebene 2 – Frontend- und Backend-Bausteine

| Frontend-Baustein | Verantwortung |
|---|---|
| Nginx | Liefert das statische Webverzeichnis aus. Verwendet Docker-DNS für den Backend-Dienst, leitet `/api/` mitsamt Präfix weiter und beantwortet `/metrics` mit `404`. |
| Oberfläche | `index.html`, `styles.css` und `app.js` bilden die bestehenden Ansichten und binden die Aktivitäten und Kontofunktionen an. `berlin-time.js` verwendet IANA-Zeitdaten des Browsers für Darstellung und explizite Zeitumstellungswahl. `date-input.js` stellt den deutschen Kalender bereit und konvertiert zwischen TT.MM.JJJJ und ISO-Kalenderdaten. |
| API-Client | `api.js` beschränkt Fetch explizit auf HTTP(S)-Ziele derselben Origin unter `/api/`. Fetch verwendet für Firefox den Modus `cors` mit `no-referrer` und bricht bei Weiterleitungen ab. Der Client kapselt Problemantworten und den flüchtigen Bearer. Das HttpOnly-Cookie dient dem Restore. Die öffentliche Oberfläche nutzt CSP mit lokalen Skripten und freigegebenem CARTO-Bildhost. |
| Karte und Ortsdaten | `geo.js`, `place-info.js`, `place-data.js` und `data/catalog.js` liefern Bezirksgeometrie und die Aufbereitung der über `/api/places` gelieferten Ortsinformationen. Leaflet, MarkerCluster und die in der Oberfläche verlinkten Quellenangaben werden lokal ausgeliefert. |
| Datenpflege | Die Skripte unter `StadtConnect/scripts/` erzeugen und prüfen Katalog- und Zusatzdaten außerhalb des laufenden Compose-Stacks. |

```mermaid
flowchart LR
    Server[server] --> HTTP[adapters::http]
    Server --> Application[core::application]
    Server --> Crypto[adapters::crypto / Argon2id]
    Server --> Postgres[adapters::postgres]
    HTTP --> In[core::ports / Katalog, Konten, Treffen und Teilnahme]
    Postgres -->|implementiert| Out[core::ports / ausgehende Ports]
    Crypto -->|implementiert| Out
    Application -. implementiert .-> In
    Application --> Out
    In --> Domain[core::domain / Orte, Konten und Treffen]
    Out --> Domain
    Application --> Domain
    Postgres --> Domain
    Postgres --> DB[(PostgreSQL)]
```

| Baustein | Verantwortung |
|---|---|
| `server` | Liest die Umgebung und verdrahtet Adapter und Anwendungsfälle. Das Binary hat getrennte Modi für HTTP-Betrieb, Provisioning und Migration. |
| `adapters::http` | Setzt den REST-Vertrag mit Axum um, bildet Fachobjekte auf JSON-Antworten ab und übersetzt Fehler in HTTP-Statuscodes. Stellt Liveness, Readiness und Metriken bereit. Die Middleware vergibt Request-IDs und erfasst HTTP-Ereignisse. |
| `core::ports` | Verträge für Katalog, Registrierung, Zugangsdaten, Sitzungen, Bearer-Identität, Treffen, Teilnahmen, Kryptografie, Quoten und Uhr. |
| `core::application` | `ListCatalogPlaces` liest den Katalog. `RegisterUniversityAccount` koordiniert Quoten, Fachregeln, Hashing und Kontoeinfügung. `AccountSessions` prüft die Zugangsdaten, verwaltet Sitzungen und liefert eine geprüfte Identität. `PublicMeetups`, `CreateMeetups` und `Participations` koordinieren Gastabfragen, Anlage und Teilnahme. |
| `core::domain` | Modelliert Ortsidentität, Lage, Kategorien und Herkunft mit `Place` und `PlaceSource`. Quellenabhängige Geometrien und Detailfelder behalten ihre JSON-Struktur. Die Regel für die Erstbefüllung verlangt 25 reale Orte mit eindeutigen IDs. Konten verwenden validierte Mailbox, Anzeigename, Geburtsdatum und Passwortlänge. |
| `adapters::postgres` | SQLx-Pool, kontrollierte Initialisierung, Katalog-Leseadapter, Konten, Sitzungs- und Bearer-Digests, transaktionale Sperren und persistente Quoten. |
| `adapters::crypto` | Argon2id mit zufälligen Salts und gemeinsamer Begrenzung auf zwei Blocking-Jobs pro Instanz. `OpaqueTokens` erzeugt und prüft SHA-256-Digests kanonischer Base64url-Geheimnisse. |

Crate-Abhängigkeiten führen von `server` zu `adapters` und `core` sowie von `adapters` zu `core`. Der Core verwendet Chrono und Chrono-TZ für Europe/Berlin sowie Serde JSON für Ortsdaten. Axum und SQLx liegen im Adapter-Crate. [arc42-Bausteinsicht](../target/05-building-block-view.md)

## HTTP-Vertrag und Erreichbarkeit

| Axum-Pfad | Methoden | Status laut Router und OpenAPI | Zugriff im lokalen Stack |
|---|---|---|---|
| `/api/auth/register` | POST | `201`, `400`, `403`, `409`, `413`, `415`, `429`, `500`, `503` | Über Nginx an Loopback, mit exakt konfigurierter Origin und Intent-Header. |
| `/api/auth/login` | POST | `200`, `400`, `401`, `403`, `409`, `413`, `415`, `429`, `500`, `503` | Origin, Host und Intent. JSON-Zugangsdaten. |
| `/api/auth/session/restore` | POST | `200`, `400`, `401`, `403`, `413`, `429`, `500`, `503` | Origin, Host und Intent. Profilgebundenes Restore-Cookie und leerer Body. |
| `/api/auth/logout` | POST | `204`, `400`, `401`, `403`, `413`, `500`, `503` | Origin, Host und Intent. Bearer und leerer Body. |
| `/api/meetups` | GET, HEAD | `200`, `400`, `429`, `500`, `503` | Gastzugriff über Nginx an Loopback. |
| `/api/meetups` | POST | `201`, `400`, `401`, `413`, `415`, `429`, `500`, `503` | Bearer, JSON bis 8 KiB. `Location` verweist auf das öffentliche Treffendetail. |
| `/api/meetups/{id}` | GET, HEAD | `200`, `400`, `404`, `429`, `500`, `503` | Gastzugriff über Nginx an Loopback. |
| `/api/meetups/{id}/participants` | POST | `201`, `400`, `401`, `404`, `409`, `413`, `429`, `500`, `503` | Bearer, leerer Body. `Location` verweist auf die eigene Teilnahme. |
| `/api/meetups/{id}/participants/me` | GET, HEAD | `200`, `400`, `401`, `404`, `500`, `503` | Bearer, privater Status des eigenen Kontos. |
| `/api/meetups/{id}/participants/me` | DELETE | `204`, `400`, `401`, `403`, `404`, `409`, `413`, `429`, `500`, `503` | Bearer, leerer Body. Rückzug vor Beginn. |
| `/api/places` | GET, HEAD | `200`, `500`, `503` | Über Nginx und direkt im Backend-Netz. |
| `/health` | GET, HEAD | `200` | Direkt im Backend-Netz. |
| `/ready` | GET, HEAD | `200`, `503` | Direkt im Backend-Netz. |
| `/metrics` | GET, HEAD | `200`, `500` bei Exportfehler | Direkt im Backend-Netz. Nginx beantwortet den öffentlichen Pfad mit `404`. |

Axum übernimmt `HEAD` aus den registrierten `GET`-Routen und entfernt den Antwortkörper. Die Middleware setzt bei allen Axum-Antworten die `X-Request-ID` einschließlich der allgemeinen `404`- und `405`-Antworten. Ein Nginx-eigenes `502` oder `504` bei einem Proxyfehler entsteht vor der Backend-Verarbeitung und hat entsprechend keine vom Backend erzeugte Request-ID. Die [OpenAPI-Datei](openapi.yaml) beschreibt den Vertrag der registrierten Axum-Operationen. Die bestehenden Router- und Stack-Tests prüfen die erwarteten Antworten und Medienformate.

## Initialisierung und Laufzeit

1. `provision` nutzt den Bootstrap-Datenbankbesitzer. In einer Transaktion werden Owner-, Migrations- und App-Rolle eingerichtet, öffentliche Schema- und Datenbankrechte entzogen und vorhandene Foundation-Objekte übertragen. Das Provisioning und der Migrationsdienst koordinieren sich über dieselbe datenbankweite Advisory-Sperre.
2. `migrate` verbindet sich mit `stadtconnect_migrator` und setzt `SET ROLE stadtconnect_owner`. SQLx prüft Historie und Checksummen und führt neue Migrationen aus. Danach werden die expliziten Objekt-Grants und der Katalogimport gemeinsam committed. Der Seed nutzt die 25 realen Einträge aus `StadtConnect/data/catalog.json` und ergänzt fehlende IDs atomar. Vorhandene Ortswerte und die erste Historienzeile bleiben erhalten.
3. Der Backend-Dienst verbindet sich als `stadtconnect_app` und öffnet den Listener, sobald der Readiness-Check erfolgreich ist. Der SQLx-Pool verwendet `READ COMMITTED`, bis zu fünf Verbindungen, drei Sekunden Gesamtzeit für die Probe, zwei Sekunden Statement- und eine Sekunde Lock-Timeout. Readiness prüft Rechte, Rollenattribute, Konto-Constraint, Sitzungs- und Treffensobjekte, die Spaltenrechte für Gastabfragen und geschützte Anlage sowie die 25 Katalogzeilen. Liveness prüft den HTTP-Listener. Bei einem DB-Ausfall antworten `/ready`, der Ortskatalog, die Gastansichten und Auth-Operationen mit `503`, sofern sie die Datenbank benötigen.

## Registrierung im geschlossenen Betrieb

Axum prüft Origin, Intent und vorhandene Fetch Metadata. Eine gültige interne Proxy-Kennung erlaubt genau die von Nginx gesetzte Client-IP. Direkte Aufrufe verwenden die TCP-Gegenstelle. PostgreSQL reserviert globales und Clientbudget. Der HTTP-Adapter liest dann höchstens 8 KiB JSON. Der Core normalisiert die Mailbox, prüft die Adressquote, validiert die Felder und verwendet ein injiziertes UTC-Zeitsignal für das Berliner Kalenderdatum. Argon2id berechnet den PHC-Hash auf dem Blocking-Pool. Der PostgreSQL-Adapter schreibt anschließend die Kontozeile. Die Antwort entsteht nach dem erfolgreichen INSERT und enthält UUID, Anzeigename und Erstellungszeit.

Die Registrierung setzt `Cache-Control: no-store` und antwortet bei fachlichen oder technischen Fehlern mit `application/problem+json`. Das Quotenfenster und der Unique-Constraint sind über Replikate hinweg wirksam. Die Quoten speichern HMAC-Digests und werden in begrenzten Batches bereinigt. SQLx protokolliert keine Statements. PostgreSQL verwendet knappe Fehlermeldungen mit deaktivierter Parameterprotokollierung. [Sicherheitskonzept und verbleibende Risiken](../target/s1/security.md)

## Anmeldung und Sitzungen im geschlossenen Betrieb

Login übernimmt die Mailbox- und Passwortvalidierung aus der Registrierung. Die Krypto-Adapterprüfung lässt ausschließlich das begrenzte S1.2-Kostenprofil zu. Der Dummy-PHC verwendet dieselben Argon2id-Kosten. Erst nach gültiger Verifikation sperrt PostgreSQL das Konto, gleicht den Hash erneut ab und legt bei weniger als fünf gültigen Sitzungen Elternzeile und Bearer gemeinsam an.

Der gemeinsame Zustand lebt in PostgreSQL. Die Laufzeit der Sitzung endet 24 Stunden nach Anlage. Ein Bearer gilt für höchstens zehn Minuten und endet spätestens mit der Sitzung. Der Axum-Extractor `AuthenticatedBearer` übersetzt das Authorization-Schema in einen Aufruf des Authentifizierungsports. Der PostgreSQL-Adapter prüft Bearer und Elternsitzung. Die Treffensanlage ruft `lock_and_revalidate` für dieselbe Sitzung in ihrer SQLx-Transaktion auf. Die Kontoidentität stammt aus der Datenbank.

Restore serialisiert die Token-Ausgabe über die Elternzeile. Gültige Tabs erhalten getrennte Bearer derselben Sitzung. Logout löscht diese Elternzeile mit FK-Kaskade und bleibt bei verspäteter Antwort ohne Cookie-Änderung. Auth-Antworten verwenden `Cache-Control: no-store`, `Referrer-Policy: no-referrer` und bei 401 eine zur Authentifizierungsart passende Challenge. [HTTP-Spezifikation](openapi.yaml) · [Sicherheitskonzept und S1.7-Browserzustand](../target/s1/security.md#sitzung-bearer-und-reload)

## Gastansichten für Treffen

`PublicMeetups` prüft die Filter und ermittelt Kalenderfenster mit einer injizierbaren Uhr in Europe/Berlin. Die Liste kombiniert Typ, Kategorie, Katalogbezirk und Datum mit `startsAt > jetzt`. `today=true` bestimmt das Berliner Datum und akzeptiert ein zusätzliches identisches `date`. Die PostgreSQL-Abfrage liest die nach Start und UUID sortierte Seite und zählt bestätigte Teilnehmer im selben Statement-Snapshot. Der opake Cursor enthält den letzten ausgegebenen Sortierschlüssel. Begonnene Treffen bleiben über ihre ID lesbar.

Axum gibt den öffentlichen Ortsauszug und ausschließlich den Anzeigenamen des Hosts aus. Der Nginx-Pfad übermittelt die vertrauenswürdige Quelladresse für die PostgreSQL-Quoten von 120 Leseanfragen je Quelle und 600 insgesamt pro UTC-Minute. GET und HEAD verwenden dieselbe Quote und liefern `Cache-Control: no-store`. [HTTP-Spezifikation](openapi.yaml)

## Geschützte Treffensanlage

`CreateMeetups` prüft Pflichtfelder, Kapazität, Sport- und Lernfelder sowie eindeutige UTC-Zeitpunkte. PostgreSQL sperrt und revalidiert Elternsitzung und Bearer, liest den realen Katalogort und prüft Kategorie und Start anhand frischer Datenbankzeit. Das Backend übernimmt die Host-ID aus der revalidierten Identität und speichert Treffen und bestätigte Host-Teilnahme in einem Commit. Die Gastprojektion dient zugleich als Antwort auf die Anlage und enthält vom Host ausschließlich den Anzeigenamen.

Die vorhandene PostgreSQL-Quotenlogik zählt bis zu 60 Schreibanfragen pro authentifiziertem Konto und UTC-Minute. Nginx reicht den Request für die 8-KiB-Prüfung an Axum weiter. [HTTP-Spezifikation](openapi.yaml)

## Eigene Teilnahme und Kapazität

Der Bearer bestimmt die Identität für alle Teilnahmeoperationen. GET und HEAD liefern den eigenen Status `host`, `confirmed` oder `none`. Die öffentliche Sicht zählt alle bestätigten Plätze einschließlich des Hosts. Sie gibt weiterhin weder Teilnahmedaten noch IDs der Teilnehmenden aus.

Für Beitritt und Rückzug sperrt PostgreSQL unter READ COMMITTED zuerst die Elternsitzung und anschließend die Treffenszeile. Ein eigenes Statement liest danach DB-Zeit, Start, Kapazität und aktuellen Teilnahmebestand. Die Transaktion prüft Bearer und Sitzung auch nach der Wartezeit am Treffen. Der Core prüft die Startfrist, den Vorrang eines Doppelbeitritts vor Vollbelegung und den Schutz des Host-Platzes. Ein wiederholter Rückzug vor Start liefert 204. Die Antwort entsteht nach dem Commit. Die Schreibquote von 60 Anfragen pro Konto und UTC-Minute gilt gemeinsam mit der Treffensanlage. [HTTP-Spezifikation](openapi.yaml)

## HTTP-Logging und Metriken

Der Server richtet `tracing-subscriber` vor dem Einlesen der Konfiguration ein. JSON-Ereignisse enthalten `timestamp`, `level`, `target` und `fields`. Startmeldungen und HTTP-Ereignisse gehen auf stdout, Startfehler auf stderr. Die Freigabeliste des Subscribers erfasst nur den Composition Root und die HTTP-Middleware. Startfehler verwenden feste Texte. Der HTTP-Adapter protokolliert nach Erstellung der Antwort `method`, `route`, `status`, `duration_ms` und `request_id`. Die Dauer stammt aus einer monotonen Uhr und endet vor der Übertragung des Antwortkörpers.

Die Middleware erzeugt für jede Axum-Anfrage eine UUID v4. Sie ersetzt einen etwaigen `X-Request-ID`-Request-Header und setzt dieselbe ID im Antwort-Header und im Log. Das gilt auch für `404`, `405` und `5xx` aus dem Backend. Die API verwendet registrierte Axum-Routenvorlagen, etwa `/api/places` oder künftig `/api/places/{id}`, und den festen Wert `unmatched` bei fehlendem Match. Standardmethoden haben feste Werte. Erweiterungsmethoden werden als `OTHER` erfasst. Query-Strings, rohe URLs, Headerwerte aus Client-Anfragen, IP-Adressen und Inhalte von Request und Response werden nicht erfasst. Nginx verwendet für Proxy-`5xx` ein eigenes JSON-Format mit festen Feldern. Die Standard-Access- und requestbezogenen Fehlerlogs bleiben unterdrückt.

`GET /metrics` liefert das Prometheus-Textformat `text/plain; version=0.0.4`. `HEAD` liefert denselben Status ohne Antwortkörper. Die Registry lebt im Backend-Prozess, und ein Prozessneustart setzt die Werte zurück.

| Metrik | Typ | Labels | Bedeutung |
|---|---|---|---|
| `stadtconnect_http_requests_total` | Counter | `method`, `route`, `status` | Abgeschlossene Backend-Anfragen nach HTTP-Statuscode. |
| `stadtconnect_http_request_duration_seconds` | Histogramm | `method`, `route` | Dauer bis zur Erstellung der Antwort mit `_bucket`, `_sum` und `_count`. Die endlichen Grenzen liegen zwischen 5 ms und 5 s, einschließlich 3 s für das Datenbank-Zeitlimit. |
| `stadtconnect_http_errors_total` | Counter | `method`, `route`, `status_class` | Fehlerantworten der Klassen `4xx` und `5xx`. |

Messreihen entstehen bei der ersten Beobachtung. IDs und andere Werte aus Anfragen bleiben aus den Labels ausgeschlossen. Healthchecks und Scrapes werden wie andere Backend-Anfragen gezählt. Der aktuelle Scrape erscheint ab dem nächsten Abruf, weil die Middleware erst nach Erstellung seiner Antwort zählt. Nginx-Antworten entstehen außerhalb der Backend-Messung.

### Betriebsfehler am Nginx-Proxy

Nginx protokolliert Antworten der Klasse `5xx` unter `/api/` als JSON auf stdout. Die Ereignisse enthalten Zeitstempel, `event=proxy_failure`, Dienstname `backend`, finalen HTTP-Status, Upstream-Status sowie Anfrage-, Verbindungs-, Header- und Antwortlaufzeiten in Sekunden. Die Upstream-Felder enthalten bei Wiederholungen eine Liste. Eine fehlende Upstream-Headerzeit erscheint als `-`. Ein weitergereichtes Backend-`503` mit Headerzeit lässt sich so vom Proxy-`502`/`504` ohne Upstream-Header unterscheiden.

Anfragepfad, Query, Client-IP, Host, Header, Nutzdaten und Upstream-Adresse bleiben außerhalb des Logformats. Nginx verwirft weiterhin die rohen requestbezogenen Fehlerlogs des virtuellen Servers. Globale Start- und Konfigurationsmeldungen bleiben sichtbar. Die Axum-Request-ID und Axum-Metriken erfassen nur Anfragen, die das Backend verarbeitet. Der isolierte Stack-Test `make compose-e2e-tests` prüft einen DB-Ausfall mit Wiederherstellung, einen gestoppten Backend-Dienst und die Registrierung über Nginx und zwei Backend-Prozesse. [NGINX-Protokollformate und Filter](https://nginx.org/en/docs/http/ngx_http_log_module.html)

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

Die Migrationen `0002_create_users.sql` und `0003_create_rate_limit_buckets.sql` ergänzen `users` und `rate_limit_buckets`. `users` speichert UUID, Anzeigename, eindeutige normalisierte ASCII-Mailbox mit C-Kollation, Geburtsdatum, PHC-Hash und UTC-Erstellungszeitpunkt. Die Quotenzeilen haben einen zusammengesetzten Primärschlüssel aus Scope, 32-Byte-HMAC und Fensterbeginn sowie einen Index auf `expires_at`. [Rollen und tatsächlich gewährte Rechte](../target/s1/persistence.md#s12-umgesetzte-rechte)

Migration `0004_create_sessions.sql` legt `sessions` und `session_access_tokens` an. UUID bzw. 32-Byte-Digest dienen als Primärschlüssel. Ein eindeutiger Restore-Digest, Konto- und Session-FKs mit Kaskade, endliche Zeitpunkte, feste Laufzeit-Constraints und Ablaufindizes sichern die Schlüsselfelder. `0005_extend_auth_rate_limit_scopes.sql` ergänzt je drei Login- und Restore-Scopes. Ein minütlicher Worker löscht bis zu 100 abgelaufene Sitzungen mit Kaskade sowie bis zu 500 abgelaufene Bearer separat. Restore räumt zuvor abgelaufene Bearer derselben Sitzung auf und hält die Obergrenze von 32 ein. [Schema und Rechte](../target/s1/persistence.md#s13-umgesetzte-rechte)

`0006_create_meetups_and_participations.sql` legt `meetups` und `participations` an. Fremdschlüssel binden Katalogort, Host und Teilnahme an gültige Zeilen. Der aufgeschobene Host-FK erzwingt die Host-Teilnahme beim Commit. CHECKs sichern Zeitfolge, Kapazitätsgrenzen und die artabhängigen Felder. `0007_extend_guest_rate_limit_scopes.sql` ergänzt die beiden Gastquoten. `0008_extend_meetup_write_rate_limit_scope.sql` ergänzt den kontobezogenen Schreibscope. [S1.6-Rechte](../target/s1/persistence.md#s16-umgesetzte-rechte)

## Lokale Verteilung

```mermaid
flowchart LR
    Host[Browser oder curl] -->|127.0.0.1:8000| F[frontend / Nginx :8080]
    F -->|proxy / HTTP :8080| B[backend / Axum :8080]
    B -->|data / TCP :5432| P[(postgres / PostgreSQL 17)]
    Provision[provision] -->|Bootstrap| P
    Migrate[migrate] -->|SET ROLE owner| P
    P --- V[(postgres-data)]
```

`proxy` verbindet Nginx und Axum. Das interne Netzwerk `data` verbindet Axum und PostgreSQL. Die Standardkonfiguration veröffentlicht den Frontend-Port auf der Loopback-Adresse. Der Backend-Port ist für Compose-Dienste erreichbar und besitzt keine Host-Portfreigabe. Interne Clients rufen `http://backend:8080/metrics` direkt auf. PostgreSQL behält das Volume `postgres-data` an `/var/lib/postgresql/data`. Im isolierten Test-Stack erreichen die Prüfungen PostgreSQL und die zwei Backend-Replikate über getrennte Loopback-Ports.

| Dienst | Docker-Healthcheck | Startbedingung |
|---|---|---|
| `postgres` | Authentifizierte TCP-Abfrage `SELECT 1` in der konfigurierten Datenbank | – |
| `provision` | Prozess-Exitcode | PostgreSQL ist `healthy` |
| `migrate` | Prozess-Exitcode | Provisioning erfolgreich abgeschlossen |
| `backend` | `GET /ready` im Container | Migration erfolgreich abgeschlossen |
| `frontend` | `GET /index.html` im Container | Backend ist `healthy` |

Die Startbedingungen gelten beim Start durch Compose. Bei einem späteren Datenbankausfall bleibt Nginx verfügbar, und der Backend-Healthcheck schlägt bis zur Wiederherstellung fehl. Nginx und Axum laufen unprivilegiert mit schreibgeschütztem Root-Dateisystem. Nginx verwendet `/tmp` als flüchtigen Speicher. Docker leitet Stoppsignale über seinen Init-Prozess an Axum weiter. Der PostgreSQL-Entrypoint richtet bei Bedarf die Dateirechte ein und startet den Datenbankserver als Benutzer `postgres`. [Lokaler Betrieb](../../README.md#vollständigen-stack-lokal-starten) · [arc42-Verteilungssicht](../target/07-deployment-view.md)

## Entwicklungswerkzeuge und Testpfade

Seit Phase 0.4 definiert `.devcontainer/` die gemeinsame Toolchain auf Debian 13 für AMD64 und ARM64. Der Workspace läuft als `vscode`. Er greift über einen Unix-Socket mit Gruppenberechtigung auf seinen eigenen privilegierten Docker-Dienst zu. Beide Container teilen den Netzwerk-Namespace, damit Tests und Portweiterleitung die Loopback-Ports des inneren Compose-Stacks erreichen. Der Docker-Dienst speichert seinen Zustand in einem eigenen Volume. Die Entwicklungsumgebung verwendet keinen Host-Docker-Socket und kein TCP für die Docker-API. [Einrichtung und Berechtigungen](../../README.md#entwicklungsumgebung)

Das Makefile ruft die bestehenden Cargo-, npm- und Compose-Befehle auf. `make integration-tests` ergänzt den PostgreSQL-Stack um das Test-Overlay für den Loopback-Zugriff. `make e2e-tests` führt die vorhandenen lokalen Playwright-Tests aus und prüft anschließend den vollständigen Stack über Nginx. Der Smoke-Test lädt das Frontend und ruft `/api/places` separat über dieselbe Origin ab. Die Betriebsprüfung vergleicht Metriken vor und nach HTTP-Anfragen, korreliert Request-IDs mit den JSON-Logs und prüft mit synthetischen Testwerten die Vertraulichkeit von Anfrageinhalten. Sie pausiert die Testdatenbank und prüft Liveness, Readiness, Fehlerzähler und Wiederherstellung. `make auth-e2e-tests` prüft Login, Restore und Logout über zwei Replikate sowie die reale Cookie-Verarbeitung in Chromium mit Nginx über HTTP und HTTPS. `make frontend-e2e-tests` prüft die integrierten Formulare, Gastfilter, Teilnahme aus getrennten Browserkontexten, Token-Schutz und DB-Ausfall. Die Docker-Testläufe verwenden pro Lauf ein eigenes Compose-Projekt, einen dynamischen Loopback-Port und eine PostgreSQL-Datenbank im Arbeitsspeicher. [Make-Befehle](../../README.md#make-befehle)

Seit Phase 0.6 enthält der Dev-Container `cargo-llvm-cov` und die passenden LLVM-Werkzeuge der Rust-Toolchain. `make unit-tests` misst die Zeilenabdeckung mit den isolierten Bibliotheks-Unit-Tests des Core und verlangt mindestens 80 Prozent. `make test` führt auch die statischen Prüfungen aus. Der FR-Testplan und die Review-Checkliste ergänzen die Arbeitsanweisungen. Release, Deployment und Update bleiben Aufgaben späterer Phasen. [Testpläne](../../testing/README.md) · [Codex-Arbeitsanweisungen](../../AGENTS.md)

## S1-Oberfläche und lokales Release

Registrierung, Login, Reload, Logout, Katalog, Treffen und Teilnahmestatus nutzen die Same-Origin-API. Web Storage hält ausschließlich Komfortfilter. Die Pflichtfilter Kategorie, Bezirk, Datum und „Heute“ gelten serverseitig über alle Cursor-Seiten. Suche, „Nur freie Plätze“ und „Diese Woche“ wirken seitenübergreifend auf die bereits geladenen Einträge. Die Oberfläche zeigt die Grenze an, solange weitere Seiten verfügbar sind.

Die Produktversion steht im Footer und ist mit `stadtconnect-server --version` im Backend-Image abrufbar. Die lokale Release-Automatisierung verbindet Docker-Image-IDs, Git-Basis, Quell-Hash und Tests im Manifest. [Lokales Release-Paket](../../README.md#lokales-release-paket)
