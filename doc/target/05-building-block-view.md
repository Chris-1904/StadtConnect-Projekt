# 5. Bausteinsicht

## 5.1 Level 1 – Whitebox Gesamtsystem

```mermaid
flowchart LR
    U[Browser] --> F[Frontend]
    F -->|Reverse Proxy / REST| B[Backend]
    B -->|SQL| P[(PostgreSQL)]
    B -->|HTTPS ab S2| T[Kartenkachel-Dienst]
    B -->|HTTPS ab S6| O[OSM / Overpass]
    B -->|ab S5, optional| M[E-Mail-Dienst]
```

Das Frontend wird an den Browser ausgeliefert; der dort ausgeführte JavaScript-Code ruft ausschließlich die eigene REST API auf. Kartenkacheln werden über einen Backend-Endpunkt bezogen, nicht direkt vom Browser. Der E-Mail-Dienst ist ein vorgeschlagener Adapter für FR-21; Anbieter offen.

| Baustein | Verantwortung / Schnittstelle |
|---|---|
| Frontend | Darstellung, Navigation, Formulare, Kartenanzeige; REST-Aufrufe; keine verbindlichen fachlichen Entscheidungen |
| Backend | REST API, Authentifizierung, Autorisierung, Geschäftslogik, Koordination von Datenzugriffen und externen Diensten |
| PostgreSQL | Persistenz von Konten, Treffen, Orten, Teilnahmen und späteren Erweiterungen; Transaktionen und Constraints |
| Kartenkachel-Dienst | Kartenhintergrund ab S2. basemap.de Web Raster ist der bevorzugte Kandidat. [Anbieterprüfung](../../plan/s2.md#kartenanbieter-und-öffentliche-nutzung) |
| OSM / Overpass | Ortsdatenquelle für serverseitigen periodischen Import ab S6 |
| E-Mail-Dienst | Versand der Bestätigungslinks ab S5; konkrete Integration offen |

## 5.2 Level 2 – Frontend und Backend

```mermaid
flowchart TD
    UI[Frontend: UI / Views] --> API[Frontend: API Client]
    MAP[Frontend: Map View] --> API
    API --> PROXY[Frontend: Nginx-Reverse-Proxy]
    PROXY --> REST[Backend: Inbound REST Adapter / Axum]
    REST --> IN[Inbound Ports]
    APP[Application / Use Cases] -. implementiert .-> IN
    APP --> DOM[Domain]
    APP --> OUT[Outbound Ports]
    IN --> DOM
    OUT --> DOM
    SQL[PostgreSQL Adapter] -. implementiert .-> OUT
    EXT[Externe Adapter] -. implementiert .-> OUT
    SQL --> DB[(PostgreSQL)]
    EXT --> X[Externe Dienste]
    ROOT[Composition Root] --> REST
    ROOT --> APP
    ROOT --> SQL
    ROOT --> EXT
```

Pfeile innerhalb der Anwendung zeigen Nutzungs- bzw. Abhängigkeitsbeziehungen; Adapter implementieren die vom Kern definierten Ports. Der Composition Root verdrahtet die konkreten Implementierungen. Domain und Application importieren weder Axum noch SQLx oder externe HTTP-Clients.

| Baustein | Aufgabe |
|---|---|
| UI / Views | Treffen, Konto, Orte, später Gruppen und Nachrichten darstellen; Eingaben sammeln |
| API Client | HTTP-Aufrufe und Bearer-Header; Fehler in UI-Zustände übersetzen |
| Map View | Leaflet-Karte mit lokalen Bibliotheken; Kachelzugriff über Backend ab S2 |
| REST Adapter | Routing, DTOs, Eingabeprüfung, Token-Prüfung, HTTP-Fehler, OpenAPI, Liveness, Readiness und HTTP-Metriken. Axum-Middleware erzeugt Request-IDs und erfasst Telemetrie |
| Inbound Ports | Aufrufverträge für die Anwendungsfälle |
| Application | Orchestrierung der Anwendungsfälle, Autorisierung, Transaktionsgrenzen |
| Domain | Fachmodelle und Regeln, z. B. Teilnehmerlimit und Altersgrenze |
| Outbound Ports | Verträge für Persistenz, Token/Passwort-Dienste, Karten, Mail und Import |
| PostgreSQL Adapter | SQLx, Migrationen, Repository- und Transaktionsimplementierung |
| Externe Adapter | Kartenkacheln, Overpass, Mail; erst in den entsprechenden Slices |
| Composition Root | Konfiguration, Aufbau der Datenbankverbindung, Initialisierung, Dependency Injection und Serverstart. Verdrahtet die DB-Prüfung für die Readiness |

### Fachliche Module

| Modul | FR | Slice |
|---|---|---|
| Accounts | 18–21 | S1, S5 |
| Meetings | 01–03, 07–13 | S1, S3, S4 |
| Participation | 04–06 | S1, S3 |
| Places | 14–17 | S1, S2, S6 |
| Groups | 22 | S7 |
| Reporting | 23 | S5 |
| Messaging | 24 | S8 |

### Vorgeschlagene Ziel-Ordnerstruktur (Cargo-Workspace)

```text
src/
  frontend/
    views/
    api/
    map/
    assets/
  backend/
    Cargo.toml
    core/src/{domain,application,ports}/
    adapters/src/{http,postgres,external,crypto,jobs}/
    adapters/migrations/
    server/src/main.rs
doc/current/  # OpenAPI und aktuelle Bausteinsicht
```

`core` (Paketname `stadtconnect-core`) enthält fachliche Module und Ports ohne I/O-Abhängigkeiten. `adapters` hängt von `core` ab. Der `server` verdrahtet beide. `UnitOfWork`, Repository-Traits, `Clock`, `PasswordHasher`, `TokenGenerator`, `Mailer`, `PlaceSource` und `TileSource` sind geplante Ports. Die [Core-Modulplanung für S1](s1/persistence.md#core-module-und-ports) beschreibt die Zuständigkeiten und Adaptergrenzen. Die Frontend-Dateien `api.js` und `session.js` werden in `api/` eingeordnet. Der Fachzustand wird über die Backend-API geladen. Nur unkritische UI-Filter dürfen dort verbleiben. Ordner entstehen bei Bedarf pro Slice.

## 5.3 REST-Schnittstelle (Zielentwurf)


Der [Ist-Vertrag](../current/openapi.yaml) beschreibt verfügbare Operationen. Der getrennte [S1-Entwurf](s1/api.md) einschließlich [OpenAPI](s1/openapi.yaml) beschreibt geplante Operationen. Die Tabelle gibt den Überblick je Slice. Fachliche Pfade liegen unter `/api`. In der Spalte Auth steht „–“ für Gastzugriff, „B“ für Bearer und „B/Host“ für die Bearer- und Host-Prüfung.

| Methode und Pfad | Auth | Zweck | FR | Slice |
|---|---|---|---|---|
| `GET/HEAD /health` | – | Interne Liveness des HTTP-Listeners | – | Foundation |
| `GET/HEAD /ready` | – | Interne Readiness mit Datenbankabfrage für den Compose-Healthcheck | – | Foundation |
| `GET/HEAD /metrics` | – | Prometheus-Metriken im internen Netz | – | Foundation |
| `GET/HEAD /api/places` | – | Vollständigen geprüften Ortskatalog abrufen | FR-14 | Foundation |
| `POST /api/auth/register` | – | Konto anlegen, unter 18 → 400 | FR-18 | S1 |
| `POST /api/auth/login` | – | Token ausstellen | FR-19 | S1 |
| `POST /api/auth/logout` | B | Aktuelle Sitzung widerrufen | FR-19 | S1 |
| `POST /api/auth/session/restore` | HttpOnly-Cookie und CSRF-Prüfung | Neuen Bearer für bestehende Sitzung ausgeben | FR-19 | S1 |
| `POST /api/auth/email-verification` | – | Bestätigungstoken aus dem Link einlösen | FR-21 | S5 |
| `GET /api/places/map` | – | Kompakte Ortsliste mit optionaler Mehrfachkategorie, Bezirk, Suchtext und Kartenausschnitt | FR-15 | S2 · Entwurf |
| `GET /api/places/metadata` | – | Bezirke, Kategorien und amtliche Grenzgeometrie mit Quellenstand | FR-15 | S2 · Entwurf |
| `GET /api/places/{id}` | – | Belegte Ortsdetails mit `null` für unbekannte Angaben | FR-16 | S2 · Entwurf |
| `GET/HEAD /api/meetups?placeId=…` | – | Kommende öffentliche Treffen am Ort als gefilterte S1-Liste | FR-16 | S2 · Entwurf |
| `GET/HEAD /api/meetups` | – | Kommende, nicht abgesagte Treffen einschließlich ausgebuchter Treffen und mit Schnellfilter „Heute“ | FR-01, FR-02 | S1 |
| `GET/HEAD /api/meetups/{id}` | – | Treffendetails (auch Ziel des Teilen-Links) | FR-03, FR-11 | S1, S4 |
| `POST /api/meetups` | B | Treffen mit bestätigter Host-Teilnahme anlegen. Quorum folgt in S3. | FR-07, FR-08 | S1, S3 |
| `PATCH /api/meetups/{id}` | B/Host | Zukünftiges Treffen bearbeiten | FR-09 | S3 |
| `POST /api/meetups/{id}/cancellation` | B/Host | Treffen absagen | FR-10 | S3 |
| `POST /api/meetups/{id}/participants` | B | Beitreten. S1: 409 wenn voll. Ab S3: Status `waitlisted` | FR-04, FR-06 | S1, S3 |
| `GET/HEAD /api/meetups/{id}/participants/me` | B | Eigene Teilnahme abrufen, Ergänzungsvorschlag | FR-04, FR-05 | S1 |
| `DELETE /api/meetups/{id}/participants/me` | B | Eigene Teilnahme vor Start zurückziehen. Nachrücken folgt in S3. | FR-05, FR-06 | S1, S3 |
| `GET /api/me/meetups` | B | Eigene und beigetretene Treffen getrennt, inkl. Absagen | FR-13 | S3 |
| `GET /api/me/profile`, `PATCH /api/me/profile` | B | Eigenes Profil inkl. Sichtbarkeit je Feld | FR-20 | S5 |
| `GET /api/users/{id}` | – | Öffentliches Profil (nur freigegebene Felder) | FR-20 | S5 |
| `POST /api/meetups/{id}/reports` | B | Treffen mit Begründung melden | FR-23 | S5 |
| `GET /api/tiles/{z}/{x}/{y}` | – | Rasterkacheln über Backend | FR-15 | S2 · Entwurf |
| `GET /api/meetups/{id}/calendar` | – | Kalenderdatei | FR-12 | S4 |
| `GET /api/groups`, `POST /api/groups` | –, B | Gruppen auflisten, anlegen | FR-22 | S7 |
| `POST /api/groups/{id}/members`, `DELETE /api/groups/{id}/members/me` | B | Gruppe beitreten, verlassen | FR-22 | S7 |
| `GET /api/meetups/{id}/messages`, `POST /api/meetups/{id}/messages` | B (Teilnehmende) | Kurznachrichten lesen, schreiben | FR-24 | S8 |

FR-17 ist ein interner Job. FR-12 wird serverseitig als Kalenderdatei bereitgestellt.

