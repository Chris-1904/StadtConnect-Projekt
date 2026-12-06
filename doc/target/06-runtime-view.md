# 6. Laufzeitsicht

Die fachlichen Sequenzen ab Abschnitt 6.1 beschreiben die angestrebten Abläufe einschließlich der späteren UI-Anbindung. Die Registrierungs-API ist seit S1.2 verfügbar. Die S1-Operationen stehen im getrennten [Vertragsentwurf](s1/api.md).

## Backend-Start und Betriebsprüfungen

Compose startet nach dem DB-Healthcheck das Provisioning und den SQLx-Migrationsdienst. Das Backend prüft vor Öffnen des HTTP-Listeners mit der eingeschränkten App-Rolle das Schema, seine Rechte und den Katalog. Im Betrieb prüft `/health` den Listener. `/ready` meldet bei Fehler oder Zeitüberschreitung `503`. Axum korreliert Antworten und strukturierte Logs über serverseitig erzeugte Request-IDs. [Implementierte Laufzeit](../current/README.md#initialisierung-und-laufzeit)

## 6.1 Registrierung und Anmeldung (FR-18, FR-19; S1)

```mermaid
sequenceDiagram
    actor U as Studierende:r
    participant F as Frontend
    participant A as REST Adapter
    participant C as Accounts Use Case
    participant D as PostgreSQL Adapter
    U->>F: Registrierungsdaten eingeben
    F->>A: POST /api/auth/register
    A->>C: Registrierung anfordern
    C->>C: Alter, Hochschul-Domäne und Passwort prüfen
    C->>D: Konto mit Passwort-Hash speichern
    D-->>C: Konto gespeichert / Konflikt
    C-->>A: Ergebnis
    A-->>F: 201 oder Validierungsfehler
    U->>F: Anmelden
    F->>A: POST /api/auth/login
    A->>C: Zugangsdaten prüfen
    C->>D: Konto laden, Session speichern
    C-->>A: Befristeter Bearer-Token
    A-->>F: Bearer im JSON und HttpOnly-Cookie
    U->>F: Seite neu laden
    F->>A: POST /api/auth/session/restore mit Cookie und CSRF-Prüfung
    A->>C: Aktive Sitzung prüfen
    C->>D: Bearer-Digest zur bestehenden Sitzung speichern
    A-->>F: Neuer Bearer im JSON
```

Passwörter werden mit Argon2id gehasht. Sitzungen sind auf 24 Stunden und fünf aktive Sitzungen je Benutzer begrenzt. Logout widerruft die aktuelle Sitzung. Der Anwendungsfall prüft auch nach Replikatwechsel denselben Sitzungszustand. Ungültige Zugangsdaten ergeben 401. Seit S1.2 liefert die Registrierungs-API bei einer normalisierten Dublette 409. Bis zur E-Mail-Bestätigung in S5 gilt geschlossener Test- und Entwicklungsbetrieb. [Sitzungsablauf und Sicherheitsgrenzen](s1/security.md#sitzung-bearer-und-reload)

## 6.2 Treffen finden und anlegen (FR-01–03, FR-07, FR-14; S1)

```mermaid
sequenceDiagram
    actor U as Nutzer:in
    participant F as Frontend
    participant A as REST Adapter
    participant C as Meetings Use Case
    participant D as PostgreSQL Adapter
    U->>F: Treffen anzeigen / filtern
    F->>A: GET /api/meetups
    A->>C: Kommende Treffen suchen
    C->>D: Gefilterte Treffen lesen
    D-->>C: Treffer
    C-->>A: Öffentliche Treffendaten
    A-->>F: 200 JSON
    U->>F: Treffen anlegen
    F->>A: POST /api/meetups + Bearer
    A->>C: Identität und Eingaben übergeben
    C->>D: Ort aus Katalog prüfen
    C->>C: Zeit, Art und Kapazität validieren
    C->>D: Treffen und Host-Teilnahme atomar speichern
    A-->>F: 201 oder Fehler
```

Gäste können suchen und Details lesen, nur angemeldete Studierende erstellen Treffen. Ungültige Daten führen zu 400, fehlende Anmeldung zu 401. Host-Rechte werden serverseitig geprüft.

## 6.3 Beitreten und Teilnahme zurückziehen (FR-04–06; S1/S3)

```mermaid
sequenceDiagram
    actor U as Studierende:r
    participant F as Frontend
    participant A as REST Adapter
    participant C as Participation Use Case
    participant D as PostgreSQL Adapter
    U->>F: Beitreten wählen
    F->>A: POST /api/meetups/id/participants + Bearer
    A->>C: Beitritt anfordern
    C->>D: Transaktion starten, Treffen sperren, Kapazität prüfen
    alt Platz frei und Teilnahme nicht vorhanden
        C->>D: Teilnahme speichern und committen
        A-->>F: 201 Teilnahme bestätigt
    else Voll ab S3 und noch nicht beigetreten
        C->>D: Wartelisteneintrag speichern und committen
        A-->>F: 201 Status waitlisted
    else Voll in S1 oder bereits beigetreten
        C->>D: Transaktion beenden
        A-->>F: 409 Konflikt
    end
    U->>F: Teilnahme zurückziehen
    F->>A: DELETE /api/meetups/id/participants/me + Bearer
    A->>C: Teilnahme entfernen
    C->>D: Transaktion: entfernen, ggf. Warteliste nachrücken
    A-->>F: 204
```

Ein eindeutiger Datenbank-Constraint auf Treffen und Nutzer verhindert doppelte Teilnahme. Kapazitätsprüfung und Einfügen erfolgen atomar. Beitritt und Rückzug prüfen die Startzeit nach Erwerb der Treffenssperre. Der Host behält seinen Platz. Die Warteliste folgt in S3. Nachrücken erfolgt in derselben Transaktion nach definierter Reihenfolge (FIFO vorgeschlagen). [Transaktionsentwurf](s1/persistence.md#transaktionen-und-zeit)

## 6.4 Weitere Laufzeitszenarien

| Szenario | Ablauf / Regeln | FR |
|---|---|---|
| Orte entdecken | Frontend lädt gefilterte Orte, Bezirksmetadaten und Kacheln über das eigene Backend. Ortsfakten und kommende Treffen am Ort haben getrennte Lade- und Fehlerzustände. [S2-Entwurf](../../plan/s2.md#api-entwurf) | 14–16 |
| Treffen organisieren | REST → Meetings → Host-Berechtigung prüfen → Änderung/Absage speichern; Teilnahmeübersicht aus DB | 08–10, 13 |
| Kalenderdatum und „Heute“ (S1) | Datumsfilter anhand der Zeitzone Europe/Berlin, kombiniert mit der Auswahl kommender Treffen | 02 |
| Teilen und Kalenderexport (S4) | Öffentlicher Detail-Link; Backend liefert Kalenderdatei | 11, 12 |
| Profil / Verifikation | Accounts prüft Identität, speichert Sichtbarkeit, erzeugt optional befristeten Bestätigungslink; Mail-Adapter versendet; öffentliche DTOs schließen E-Mail und Geburtsdatum aus | 20, 21 |
| Treffen melden | Angemeldete Person sendet Begründung; Reporting speichert Meldung; Moderationsprozess bleibt offen | 23 |
| Ortsimport | Geplanter serverseitiger Job → Overpass-Adapter → Prüfung und Aufbereitung → Katalog aktualisieren, Quelle und Abrufdatum speichern; bei Fehler letzten gültigen Katalog behalten | 17 |
| Gruppen | Groups prüft Mitgliedschaft, speichert Beitritt/Austritt und verknüpft wiederkehrende Treffen | 22 |
| Nachrichten | Messaging prüft Teilnahme am Treffen und speichert Nachricht; Abruf über REST (Polling als Vorschlag) | 24 |

Der Importjob muss bei horizontaler Skalierung nur einmal pro Intervall laufen (z. B. Datenbank-Lock). Externe Fehler werden kontrolliert behandelt, ohne Kernfunktionen für Treffen unnötig zu blockieren.

## 6.5 Ortsimport (S6)

```mermaid
sequenceDiagram
    participant J as Job-Adapter
    participant C as PlaceImport
    participant D as PostgreSQL Adapter
    participant O as Overpass Adapter
    J->>C: Periodischer Import
    C->>D: Job-Sperre beziehen
    alt Sperre erhalten
        C->>O: Ortsdaten abrufen
        alt Abruf erfolgreich
            C->>C: Daten prüfen und klassifizieren
            C->>D: Katalog aktualisieren, Quelle und Datum speichern
        else Abruf fehlgeschlagen
            C->>C: Fehler protokollieren, Bestand erhalten
        end
        C->>D: Sperre freigeben
    else Job läuft bereits
        C-->>J: Intervall überspringen
    end
```
