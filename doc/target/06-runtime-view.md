# 6. Laufzeitsicht

Die fachlichen Sequenzen ab Abschnitt 6.1 beschreiben geplante Abläufe. Die vorgeschlagenen API-Pfade werden mit der Umsetzung in OpenAPI konkretisiert.

## Backend-Start und Betriebsprüfungen

Der Server liest die Umgebung, baut einen SQLx-Pool auf, wendet Migrationen mit SQLx-Sperre an und ergänzt fehlende Seed-Orte in einem atomaren Insert. Der HTTP-Listener startet nach erfolgreicher Initialisierung. Im Betrieb prüft `/health` allein den Listener. `/ready` fragt die Datenbank ab und meldet bei Fehler oder Zeitüberschreitung `503`. Axum korreliert Antworten und strukturierte Logs über serverseitig erzeugte Request-IDs. [Implementierte Laufzeit](../current/README.md#initialisierung-und-laufzeit)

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
    A-->>F: Token
```

Passwörter werden mit Argon2id gehasht (Vorschlag), Tokens zufällig erzeugt und serverseitig nur als Hash gespeichert. Logout widerruft die Session. Ungültige Zugangsdaten ergeben 401; doppelte E-Mail 409. E-Mail und Geburtsdatum bleiben privat. Bestätigung der Hochschul-E-Mail folgt erst S5.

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
    C->>D: Treffen speichern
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

Ein eindeutiger Datenbank-Constraint auf Treffen und Nutzer verhindert doppelte Teilnahme. Kapazitätsprüfung und Einfügen erfolgen atomar, auch bei mehreren Backend-Instanzen. Wartelisten sind erst S3 verfügbar; Nachrücken erfolgt in derselben Transaktion nach definierter Reihenfolge (FIFO vorgeschlagen).

## 6.4 Weitere Laufzeitszenarien

| Szenario | Ablauf / Regeln | FR |
|---|---|---|
| Orte entdecken | Frontend fragt Backend nach Orten/Details und Kartenkacheln; Backend liest Katalog bzw. Kachel-Adapter; unbekannte Angaben bleiben unbekannt | 14–16 |
| Treffen organisieren | REST → Meetings → Host-Berechtigung prüfen → Änderung/Absage speichern; Teilnahmeübersicht aus DB | 08–10, 13 |
| Kalenderdatum und „Heute“ (S1) | Datumsfilter anhand der Zeitzone Europe/Berlin (Vorschlag) | 02 |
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
