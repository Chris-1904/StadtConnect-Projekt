# 8. Querschnittliche Konzepte

## 8.1 Domänen- und Datenmodell

```mermaid
erDiagram
  USERS ||--o{ SESSIONS : besitzt
  USERS ||--o{ MEETUPS : "ist Host von"
  USERS ||--o{ PARTICIPATIONS : nimmt_teil
  MEETUPS ||--o{ PARTICIPATIONS : hat
  PLACES ||--o{ MEETUPS : "findet statt an"
  USERS ||--o{ REPORTS : meldet
  MEETUPS ||--o{ REPORTS : "wird gemeldet"
  MEETUPS ||--o{ MESSAGES : "enthält"
  USERS ||--o{ MESSAGES : schreibt
  GROUPS ||--o{ GROUP_MEMBERS : hat
  USERS ||--o{ GROUP_MEMBERS : ist
  GROUPS |o--o{ MEETUPS : "wiederkehrend in"

  USERS {
    uuid id PK
    text name
    text email UK
    date birth_date
    text password_hash
    timestamptz email_verified_at
    jsonb profile
  }
  SESSIONS {
    bytea token_hash PK
    uuid user_id FK
    timestamptz expires_at
  }
  PLACES {
    text id PK
    text name
    text district
    text_array categories
    float lat
    float lon
    jsonb details
    text source
    timestamptz retrieved_at
  }
  MEETUPS {
    uuid id PK
    text kind
    text title
    text place_id FK
    uuid host_id FK
    timestamptz starts_at
    text meeting_point
    int max_participants
    int min_participants
    text level_or_topic
    text status
    uuid group_id FK
  }
  PARTICIPATIONS {
    uuid meetup_id PK
    uuid user_id PK
    text status
    timestamptz joined_at
  }
  GROUPS {
    uuid id PK
    text name
    uuid owner_id FK
  }
  GROUP_MEMBERS {
    uuid group_id PK
    uuid user_id PK
  }
  REPORTS {
    uuid id PK
    uuid meetup_id FK
    uuid reporter_id FK
    text reason
  }
  MESSAGES {
    uuid id PK
    uuid meetup_id FK
    uuid author_id FK
    text body
    timestamptz created_at
  }
```

- `PARTICIPATIONS.status` ist `confirmed` oder `waitlisted`. Die Reihenfolge der Warteliste ergibt sich aus `joined_at`.
- `MEETUPS.status` ist `active` oder `cancelled`. „Findet statt“ (FR-08) wird nicht gespeichert, sondern aus bestätigten Teilnahmen ≥ `min_participants` berechnet.
- `USERS.profile` enthält Stadtbezirk, Studiengang und Interessen samt Sichtbarkeit je Feld (FR-20).
- Tabellen entstehen pro Slice per Migration: S1 `users`, `sessions`, `places`, `meetups`, `participations`, S5 `reports` und Bestätigungstokens, S7 `groups`, `group_members`, S8 `messages`.

## 8.2 Authentifizierung und Autorisierung

| Rolle | Erkennung | Darf |
|---|---|---|
| Gast | kein Token | alle `GET`-Endpunkte ohne Auth (Treffen, Orte, öffentliche Profile, Gruppen) |
| Studierende:r | gültiges Bearer-Token | zusätzlich beitreten, anlegen, melden, Profil, Gruppen, ab S5 nur mit bestätigter E-Mail |
| Host | Token **und** `meetup.host_id == user.id` | eigenes Treffen bearbeiten, absagen |
| Teilnehmende:r | Token **und** bestätigte Teilnahme | Nachrichten des Treffens lesen und schreiben (S8) |

- **Authentifizierung** im HTTP-Adapter (axum-Extractor `AuthUser`), **Autorisierung** im Anwendungsfall, weil sie Fachdaten braucht (Host, Teilnahme).
- Tokens: 32 Byte Zufall, Base64url, in der DB nur als SHA-256-Hash. Logout löscht die Session (ADR-006).
- Passwörter: argon2id mit Salt (Issue #29), Mindestlänge als noch zu bestätigender Vorschlag.

Der Browser hält den Bearer-Token möglichst nur im Arbeitsspeicher; erneutes Anmelden nach Reload ist ein akzeptierter Nachteil. Token-Laufzeit bleibt offen. Bestätigungstokens werden gehasht, befristet und einmalig genutzt.

## 8.3 Datenschutz

- E-Mail und Geburtsdatum stehen in keiner öffentlichen Antwort. Es gibt getrennte DTOs für das eigene und das öffentliche Profil (FR-20).
- Öffentliche Treffendetails zeigen vom Host nur Namen und freigegebene Profilfelder.
- Datensparsamkeit: Gespeichert wird das Geburtsdatum (für die Altersprüfung nach FR-18 gefordert), aber keine Telefonnummer und kein Standort der Nutzenden.
- Logs enthalten keine Passwörter, Tokens oder E-Mail-Adressen.

## 8.4 Validierung und Fehlerbehandlung

- Fachliche Validierung in der Domäne (Konstruktoren und Methoden liefern `Result<_, DomainError>`), syntaktische Validierung bei der DTO-Deserialisierung.
- Einheitliche Abbildung im HTTP-Adapter auf `application/problem+json` (RFC 9457) mit Feldfehlern:

| Fehlerart | HTTP |
|---|---|
| Ungültige Eingabe (z. B. unter 18, Datum vergangen) | 400 |
| Kein oder ungültiges Token | 401 |
| Keine Berechtigung (nicht Host, E-Mail unbestätigt) | 403 |
| Nicht gefunden | 404 |
| Konflikt (ausgebucht, Doppelbeitritt, E-Mail vergeben, abgesagt) | 409 |
| Unerwarteter Fehler (Details nur im Log) | 500 |

## 8.5 Zeit und Zeitzonen

Zeitpunkte werden als `timestamptz` gespeichert und in UTC über die API übertragen (ISO 8601). Das Frontend zeigt sie in Europe/Berlin an und nutzt dafür die vorhandenen relativen Angaben „Heute“ und „Morgen“ (Issue #20). Der Filter „Heute“ (FR-02) wird im Backend für den Kalendertag in Europe/Berlin berechnet (Vorschlag). Die aktuelle Zeit kommt immer über den Port `Clock`, damit Tests deterministisch sind.

## 8.6 Teststrategie

| Ebene | Gegenstand | Werkzeug | Aufruf |
|---|---|---|---|
| Domäne | Fachregeln (Alter, Plätze, Warteliste, Host-Rechte) | `cargo test`, ohne I/O | `make unit-tests` |
| Anwendungsfälle | Abläufe mit In-Memory-Adaptern und fester `Clock` | `cargo test` | `make unit-tests` |
| PostgreSQL-Adapter | Abfragen, Migrationen, gleichzeitige Beitritte | `cargo test` mit `#[sqlx::test]` gegen die Compose-DB | `make unit-tests` |
| API-Vertrag | Antworten entsprechen `openapi.yaml` | Tests gegen den laufenden Router | `make unit-tests` |
| End-to-End | Nutzerabläufe im Browser | Playwright (wie im Prototyp) gegen `docker compose` | `make e2e-tests` |

Mindestens 80 % Unit-Test-Coverage der Backend-Geschäftslogik mit Bericht. E2E-Testpläne unter `testing/` verlinken FR-IDs. Review je Issue anhand Checkliste.

## 8.7 Konfiguration und Logging

- Konfiguration ausschließlich über Umgebungsvariablen (siehe Abschnitt 7), kein Secret im Repo (C05).
- Strukturierte JSON-Logs mit `tracing` auf stdout, sichtbar per `docker compose logs`. Jede Anfrage bekommt eine Request-ID (tower-http). `/metrics` sowie Health Checks für beide Anwendungscontainer sind vorgesehen.

## 8.8 Geodaten, Lizenzen und Attribution

Bezirksgrenzen und Ortsgeometrien stammen aus amtlichen Daten der Stadt Mannheim (dl-de/by-2-0) bzw. OSM (ODbL). Jeder Ort speichert `source` und `retrieved_at` (FR-17). Das Frontend behält den Bereich „Quellen & Lizenzen“ und die Kartenattribution des Prototyps. Unbelegte Angaben erscheinen als „nicht bekannt“ (FR-16), nie als Schätzung.

## 8.9 Benutzbarkeit und Barrierefreiheit

Das Frontend behält die Eigenschaften des Prototyps: responsive von 320 bis 1440 px, Tastaturbedienung, ARIA-Ansagen (`announce`), Rückfrage vor dem Verwerfen von Eingaben (Issue #22). API-Fehler erscheinen als Feldfehler im jeweiligen Formular.
