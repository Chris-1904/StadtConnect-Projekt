# 8. Querschnittliche Konzepte

## 8.1 Domänen- und Datenmodell

Das Diagramm beschreibt das Zielmodell über mehrere Slices. Den S1-Umfang mit Zeit-, Schlüssel- und Rollenregeln definiert der [S1-Datenbankentwurf](s1/persistence.md#schema). Die Foundation implementiert die Tabelle `places` mit eigenen Quellfeldern und JSONB-Geometrie. [Ist-Datenbankschema](../current/README.md#datenbankschema)

```mermaid
erDiagram
  USERS ||--o{ SESSIONS : besitzt
  SESSIONS ||--o{ SESSION_ACCESS_TOKENS : autorisiert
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
    text display_name
    text email_normalized UK
    date birth_date
    text password_hash
    timestamptz email_verified_at
    jsonb profile
  }
  SESSIONS {
    uuid id PK
    uuid user_id FK
    bytea restore_token_hash UK
    timestamptz expires_at
  }
  SESSION_ACCESS_TOKENS {
    bytea token_hash PK
    uuid session_id FK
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
    text category
    text title
    text place_id FK
    uuid host_id FK
    timestamptz starts_at
    timestamptz ends_at
    text meeting_point
    int max_participants
    int min_participants
    text level
    text topic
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

- Ab S3 ist `PARTICIPATIONS.status` `confirmed` oder `waitlisted`. Die Reihenfolge der Warteliste ergibt sich aus `joined_at`.
- Ab S3 ist `MEETUPS.status` `active` oder `cancelled`. „Findet statt“ (FR-08) wird nicht gespeichert, sondern aus bestätigten Teilnahmen ≥ `min_participants` berechnet.
- `USERS.profile` enthält Stadtbezirk, Studiengang und Interessen samt Sichtbarkeit je Feld (FR-20).
- Die Foundation enthält `places`. S1 plant `users`, `sessions`, `session_access_tokens`, `meetups`, `participations` und gemeinsame Rate-Buckets. S5 ergänzt `reports` und Bestätigungstokens. S7 ergänzt `groups` und `group_members`, S8 `messages`.

## 8.2 Authentifizierung und Autorisierung

| Rolle | Erkennung | Darf |
|---|---|---|
| Gast | kein Token | alle `GET`-Endpunkte ohne Auth (Treffen, Orte, öffentliche Profile, Gruppen) |
| Studierende:r | gültiges Bearer-Token | zusätzlich beitreten, anlegen, melden, Profil, Gruppen, ab S5 nur mit bestätigter E-Mail |
| Host | Token **und** `meetup.host_id == user.id` | eigenes Treffen bearbeiten, absagen |
| Teilnehmende:r | Token **und** bestätigte Teilnahme | Nachrichten des Treffens lesen und schreiben (S8) |

- Der HTTP-Adapter übergibt den Bearer zur Sessionprüfung über einen eingehenden Port. Die Anwendung prüft die fachliche Berechtigung und bestätigt bei Änderungen den Sitzungszustand in der Fachtransaktion.
- Für S1 sind Argon2id, zentral widerrufbare, opaque Bearer-Tokens, Sessions von 24 Stunden und maximal fünf aktive Sessions je Konto verbindlich. Der vorgeschlagene Browserablauf hält den Bearer im Arbeitsspeicher und nutzt ausschließlich beim Restore ein getrenntes HttpOnly-Cookie. Ablauf und Widerruf werden über PostgreSQL geprüft. Die E-Mail-Bestätigung folgt mit S5. [S1-Sicherheitsentwurf](s1/security.md)

## 8.3 Datenschutz

- E-Mail und Geburtsdatum stehen in keiner öffentlichen Antwort. Es gibt getrennte DTOs für das eigene und das öffentliche Profil (FR-20).
- Öffentliche S1-Treffendetails zeigen vom Host ausschließlich den Anzeigenamen. Freigegebene Profilfelder gemäß FR-20 folgen mit S5.
- Datensparsamkeit: Gespeichert wird das Geburtsdatum (für die Altersprüfung nach FR-18 gefordert), aber keine Telefonnummer und kein Standort der Nutzenden.
- Logs enthalten keine Passwörter, Tokens oder E-Mail-Adressen.

## 8.4 Validierung und Fehlerbehandlung

- Fachliche Validierung in der Domäne (Konstruktoren und Methoden liefern `Result<_, DomainError>`), syntaktische Validierung bei der DTO-Deserialisierung.
- Für neue fachliche APIs ist eine einheitliche Abbildung im HTTP-Adapter auf `application/problem+json` (RFC 9457) mit Feldfehlern vorgesehen. Der bestehende Ortsendpunkt verwendet die in OpenAPI beschriebenen JSON-Fehler.

Die Statuscodes, stabilen Fehlercodes, Request-ID und Feldfehler sind im [S1-Fehlervertrag](s1/api.md#fehlerformat-und-stabile-codes) beschrieben.

## 8.5 Zeit und Zeitzonen

Zeitpunkte werden als `timestamptz` gespeichert und in UTC über die API übertragen. Das Frontend zeigt sie in Europe/Berlin an. Alter und „Heute“ beziehen sich auf das Berliner Kalenderdatum. `Clock` liefert die testbare Fachzeit. Bei konkurrierenden Mutationen stellt der Transaktionsport die Entscheidungszeit nach Sperrerwerb bereit. [S1-Zeitregeln](s1/README.md#zeitregeln)

## 8.6 Teststrategie

| Ebene | Gegenstand | Werkzeug | Aufruf |
|---|---|---|---|
| Domäne | Fachregeln (Alter, Plätze, Warteliste, Host-Rechte) | `cargo test`, ohne I/O | `make unit-tests` |
| Anwendungsfälle | Abläufe mit In-Memory-Adaptern und fester `Clock` | `cargo test` | `make unit-tests` |
| PostgreSQL-Adapter | Abfragen, Migrationen, Seed und mit S1 gleichzeitige Beitritte | Cargo-Integrationstest mit isolierter Compose-DB | `make integration-tests` |
| API-Vertrag | Antworten entsprechen `openapi.yaml` | Tests gegen den laufenden Router | `make unit-tests` |
| Browser | Prototyp, lokale Daten und simulierte Dienste | Playwright | `make e2e-tests` |
| End-to-End | Nutzerabläufe im Browser und Betriebsprüfungen am Stack | Playwright (wie im Prototyp) gegen `docker compose` | `make e2e-tests` |

Mindestens 80 % Zeilenabdeckung der Geschäftslogik aus Core-Unit-Tests. `cargo-llvm-cov` erzeugt HTML und LLVM-JSON. PostgreSQL-, API-Vertrags-, Browser- und E2E-Prüfungen laufen getrennt von der Messung. Die FR-Matrix und die Review-Checkliste pflegen die Nachweise. [Testpläne und Prüfstrategie](../../testing/README.md#pruefstrategie-je-aenderung)

## 8.7 Konfiguration und Logging

- Konfiguration ausschließlich über Umgebungsvariablen (siehe Abschnitt 7), kein Secret im Repo (C05).
- Der Backend-Server schreibt strukturierte JSON-Ereignisse mit `tracing` auf stdout und Startfehler auf stderr. Eine Axum-Middleware setzt pro Anfrage eine UUID v4, gibt sie als `X-Request-ID` zurück und erfasst Status, Routenvorlage und Dauer. Der interne Endpunkt `/metrics` exportiert Prometheus-Metriken. `/health` und `/ready` trennen Liveness und Datenbank-Readiness. [HTTP-Telemetrie](../current/README.md#http-logging-und-metriken)

## 8.8 Geodaten, Lizenzen und Attribution

Bezirksgrenzen und Ortsgeometrien stammen aus amtlichen Daten der Stadt Mannheim (dl-de/by-2-0) bzw. OSM (ODbL). Jeder Ort speichert `source` und `retrieved_at` (FR-17). Das Frontend behält den Bereich „Quellen & Lizenzen“ und die Kartenattribution des Prototyps. Unbelegte Angaben erscheinen als „nicht bekannt“ (FR-16), nie als Schätzung.

## 8.9 Benutzbarkeit und Barrierefreiheit

Das Frontend behält die Eigenschaften des Prototyps: responsive von 320 bis 1440 px, Tastaturbedienung, ARIA-Ansagen (`announce`), Rückfrage vor dem Verwerfen von Eingaben (Issue #22). API-Fehler erscheinen als Feldfehler im jeweiligen Formular.
