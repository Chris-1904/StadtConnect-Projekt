# Aktuelle Architektur von StadtConnect Mannheim

## Ebene 1 – Systembausteine

```mermaid
flowchart LR
    Browser --> Prototyp[Browser-Prototyp]
    Client[HTTP-Client] -->|GET und HEAD| Backend[Rust-Backend]
    Backend -->|SQLx| DB[(PostgreSQL)]
```

Der Browser-Prototyp unter `StadtConnect/` nutzt seine lokalen Daten und Demo-Funktionen. In Phase 0.2 stellt das eigenständig laufende Backend den geprüften Ortskatalog für FR-14 bereit. Damit steht die Auswahlgrundlage für FR-07 im geplanten ersten Vertical Slice zur Verfügung. [Anforderungen](../../requirements/functional-requirements.md) · [Slice-Plan](../../plan/slices.md) · [OpenAPI-Vertrag](openapi.yaml)

## Ebene 2 – Backend-Bausteine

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
| `server` | Liest die Umgebung, verbindet sich mit PostgreSQL, initialisiert die Datenbank und verdrahtet Adapter und Anwendungsfall. |
| `adapters::http` | Setzt den REST-Vertrag mit Axum um, bildet Fachobjekte auf JSON-Antworten ab und übersetzt Fehler in HTTP-Statuscodes. |
| `core::ports` | Definiert den eingehenden Port `ListPlaces`, den ausgehenden Leseport `PlaceRepository` und die Fehlerarten des Lesezugriffs. |
| `core::application` | Der Anwendungsfall `ListCatalogPlaces` liest den Katalog über den Repository-Port. |
| `core::domain` | Modelliert Ortsidentität, Lage, Kategorien und Herkunft mit `Place` und `PlaceSource`. Quellenabhängige Geometrien und Detailfelder behalten ihre JSON-Struktur. |
| `adapters::postgres` | Verwaltet SQLx-Pool, Schema und Initialimport. Der Leseadapter lädt Orte aus PostgreSQL und übersetzt Zeilen in das Fachmodell. |

Crate-Abhängigkeiten führen von `server` zu `adapters` und `core` sowie von `adapters` zu `core`. Der Core verwendet Chrono und die JSON-Datenstrukturen von Serde JSON. Axum und SQLx liegen im Adapter-Crate. [arc42-Bausteinsicht](../target/05-building-block-view.md)

## Initialisierung und Laufzeit

1. Der Composition Root liest `DATABASE_URL`, `STADTCONNECT_HOST` und `STADTCONNECT_PORT`. SQLx baut einen Pool mit bis zu fünf Verbindungen und einer Wartezeit von bis zu drei Sekunden pro Verbindungsbezug auf.
2. SQLx führt die eingebetteten, versionierten Migrationen aus `src/backend/adapters/migrations/` aus. Die Datenbank protokolliert Version, Prüfsumme und Ergebnis in `_sqlx_migrations`. Der Initialimport liest die beim Build eingebetteten `items` aus `StadtConnect/data/catalog.json`. Er prüft Schemaversion, Anzahl, Eindeutigkeit der IDs und `real`. Ein parametriertes SQL-Statement fügt die 25 Datensätze atomar ein. Der Primärschlüssel und `ON CONFLICT (id) DO NOTHING` schützen auch bei überlappenden Starts. Bei einem erneuten Lauf bleiben vorhandene Datensätze erhalten und fehlende IDs werden ergänzt.
3. Der HTTP-Listener startet nach erfolgreicher Initialisierung. Fehlt die Verbindungs-URL oder scheitert die Initialisierung, beendet sich das Backend mit einem Fehler. Im laufenden Betrieb liefert `GET /api/places` den sortierten Datenbankbestand mit `200`, bei Verbindungsverlust oder Zeitüberschreitung `503` und bei anderen Lesefehlern `500`. `HEAD /api/places` liefert denselben Status ohne Antwortkörper. `GET /health` und `HEAD /health` zeigen die Erreichbarkeit des HTTP-Prozesses an.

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

`compose.yaml` startet PostgreSQL 17 mit einem Healthcheck und einem projektspezifischen Volume. Der Datenbank-Port und der Standard-HTTP-Port sind lokal an `127.0.0.1` gebunden. Der Integrationstest nutzt ein eigenes Schema und kann über ein separates Compose-Projekt mit einem anderen Host-Port laufen. Start, Stopp, Konfiguration und Prüfungen sind in der Projekt-README beschrieben. [Lokaler Betrieb](../../README.md#rust-backend-lokal-starten-und-prüfen)
