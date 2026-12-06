# S1 · Entwurf des REST-Vertrags

Dieser Vertragsentwurf beschreibt geplante Operationen und den S1-Rahmen. Für Registrierung, Login, Restore, Logout sowie die Gastabfragen, die geschützte Treffensanlage und eigene Teilnahmen gilt der Ist-Vertrag. Die zugehörige [OpenAPI-Datei](openapi.yaml) verwendet einen reservierten Beispielhost. Je Paket kommen die tatsächlich umgesetzten Operationen und Vertragstests in den [Ist-Vertrag](../../current/openapi.yaml). `GET/HEAD /api/places` bleibt die kompatible Quelle für die Ortsauswahl. Alle Gastoperationen sind bis zur Betriebsfreigabe nur innerhalb des geschlossenen Stacks erreichbar. [OpenAPI 3.1.2](https://spec.openapis.org/oas/v3.1.2.html)

## Konventionen

- Pfade und JSON-Feldnamen sind case-sensitive. Pfad-UUIDs sind kanonische UUIDs. Orts-IDs sind nicht leere Katalog-Textwerte. Unbekannte oder doppelte Body- und Query-Felder liefern 400. JSON-Requests sind auf 8 KiB begrenzt. Als Körper gekennzeichnete Requests verwenden `Content-Type: application/json`. POST- und DELETE-Operationen ohne Request-Body lehnen einen nicht leeren Body mit 400 bzw. einen übergroßen Body mit 413 ab. GET und HEAD verwenden ausschließlich Pfad und Query als Eingabe.
- Daten im Format `YYYY-MM-DD` verwenden den gregorianischen Kalender. Zeitpunkte sind UTC mit großem `T` und `Z`, Sekunden und optional 1–6 Nachkommastellen, etwa `2026-10-25T01:30:00Z`. Jahr 0001 bis 9999, gültige Kalender- und Uhrzeitwerte, keine Schaltsekunde. Die API weist fehlende Zone, UTC-Offsets und Eingaben mit größerer Präzision zurück. `endsAt` ist beim Anlegen optional und nullable, im Detail immer vorhanden mit `null` für unbekannt. Die Zeitinterpretation folgt den [Berliner Kalenderregeln](README.md#zeitregeln).
- Fachliche Freitexte werden an den Rändern getrimmt und in Unicode-Skalarwerten begrenzt. Passwörter werden unverändert verarbeitet. Der Server kodiert JSON und der Browser stellt Texte sicher dar.
- Jede vom S1-Adapter erzeugte Antwort hat eine neue serverseitige UUID v4 in `X-Request-ID` und `Cache-Control: no-store`. HEAD spiegelt die jeweilige GET-Semantik mit Status und Headern und ohne Antwortkörper. 204-Antworten haben keinen Antwortkörper. Nginx-Proxyfehler und sonstige Foundation-Routen behalten ihren eigenen bestehenden Vertrag. S1-Extraktor- und Routerfehler werden bei zuordenbarer S1-Route in das gemeinsame Format übersetzt.

## Operationen

| Methode und Pfad | Zugriff und Request | Erfolg | FR / Paket |
|---|---|---|---|
| `POST /api/auth/register` | Gast mit Origin und Intent-Header. JSON mit `displayName`, `email`, `birthDate`, `password`. | 201 · Privates Kontoergebnis. Anschließend separater Login. | FR-18 · S1.2 umgesetzt |
| `POST /api/auth/login` | Gast mit Origin und Intent-Header. JSON mit `email`, `password`. | 200 · Private Konto- und Sitzungsdaten und Bearer im JSON. Restore-Geheimnis in `Set-Cookie`. | FR-19 · S1.3 umgesetzt |
| `POST /api/auth/session/restore` | HttpOnly-Restore-Cookie, Origin und Intent-Header. Ohne Body. | 200 · Neuer Bearer mit privatem Sitzungszustand. Die Session-ID und das endgültige Sitzungsende bleiben gleich. | FR-19 · S1.3 umgesetzt |
| `POST /api/auth/logout` | Bearer, Origin und Intent-Header. Ohne Body. | 204 · Diese Sitzung samt aller zugehörigen Bearer widerrufen. | FR-19 · S1.3 umgesetzt |
| `GET/HEAD /api/meetups` | Gast. Optionale Filter und Pagination. | 200 · Öffentliche Liste mit `items` und `nextCursor`. Keine Treffer ergeben ein leeres Array und `nextCursor: null`. | FR-01/02 · S1.4 umgesetzt |
| `GET/HEAD /api/meetups/{id}` | Gast. UUID im Pfad. | 200 · Öffentliches Treffendetail. Ein bereits begonnenes Treffen bleibt über seine ID lesbar. | FR-03 · S1.4 umgesetzt |
| `POST /api/meetups` | Bearer. JSON für ein Sport- oder Lerntreffen. Host aus der Sitzung. | 201 · Öffentliches Treffendetail, `Location: /api/meetups/{id}`. Freie Plätze entsprechen anfangs Kapazität minus eins. | FR-07/14 · S1.5 umgesetzt |
| `POST /api/meetups/{id}/participants` | Bearer. UUID im Pfad, ohne Body. | 201 · Eigener Teilnahmestatus, `Location: /api/meetups/{id}/participants/me`. | FR-04 · S1.6 umgesetzt |
| `DELETE /api/meetups/{id}/participants/me` | Bearer. UUID im Pfad, ohne Body. | 204 · Eigene Teilnahme gelöscht. Bei einem zukünftigen Treffen vor Beginn liefert erneuter Rückzug ohne bestehende Teilnahme ebenfalls 204. | FR-05 · S1.6 umgesetzt |
| `GET/HEAD /api/meetups/{id}/participants/me` | Bearer. Eigene Teilnahmeauskunft für die UI nach Reload. | 200 · `status: host\|confirmed\|none`, bei `none` ist `joinedAt: null`. Nur Status des authentifizierten Kontos. | FR-04/05 · S1.6 umgesetzt |

Gemeinsamer Origin-/Intent-Header und Cookie-Attribute sind im [Sicherheitsentwurf](security.md#cookie-und-csrf) definiert. Bei einem fehlenden oder ungültigen Bearer gehen geschützte Pfade mit 401 ab. Wiederholung eines bestätigten Beitritts liefert 409. Bei Auth-Login ohne gültige Zugangsdaten gilt derselbe 401-Fehler für unbekanntes Konto und falsches Passwort. Wiederholung des Logouts nach Widerruf liefert 401.

### Trefferliste

`type=sport|study`, `category` als exakter Katalogkategorienwert und `district=Lindenhof|Neckarau|Rheinau` werden per UND kombiniert. `date` ist ein lokaler Kalendertag. `today=true` wählt den heutigen Berliner Kalendertag, `today=false` entspricht dem ausgelassenen Parameter. `today=true` und ein Datum, das diesem Tag widerspricht, 400. Das identische Datum ist zulässig. Die Uhr wird pro Anfrage einmal ausgewertet. Für jedes Treffenelement gilt `startsAt > jetzt`, auch beim Heute-Filter. Bezirksfilter verwenden den Bezirk des Katalogorts.

Sortierung ist aufsteigend nach `startsAt`, dann nach `id`. Die Liste verwendet Keyset-Pagination mit `limit` (1–100, Standard 50) und einem opaken, größenbegrenzten `cursor` aus dem letzten ausgegebenen Sortierschlüssel. Der Server validiert das dekodierte Format und bindet Werte parametrisiert. Der Client verwendet denselben Filtersatz und setzt bei jeder Filteränderung den Cursor zurück. Seiten sind einzelne Snapshots. Die Termine und freien Plätze können sich zwischen Abrufen ändern.

### Anlage und Felder

Der Entwurf verwendet die JSON-Felder `kind`, `category`, `title`, `description`, `placeId`, `startsAt`, `endsAt`, `meetingPoint`, `maxParticipants`, `level` und `topic`. Beschreibung ist vorgeschlagen als optional mit bis zu 800 Zeichen. Titel hat 1–90, Treffpunkt 1–180, Lernthema 1–100 Zeichen. Der Ort muss existieren und die gewählte Kategorie besitzen. Die Orts-ID ist auf 128 Zeichen begrenzt. `study` verwendet `Bibliotheken` und ein verpflichtendes `topic`. `sport` verwendet eine Sportkategorie und ein Sportniveau. Das optionale `level` verwendet die Werte `all`, `beginner`, `advanced` und hat bei Auslassung den Standard `all`. Ein Feld der anderen Treffensart ist bei Anlage ungültig. Die Antwort stellt das jeweils nicht anwendbare Feld als `null` dar.

| Antwort | Felder und Sichtbarkeit |
|---|---|
| `MeetupList` | Öffentlich. `items[]` mit `id`, `kind`, `category`, `title`, `place` (`id`, `name`, `district`), `startsAt`, `endsAt`, `maxParticipants`, `availablePlaces`. `nextCursor` nullable. |
| `MeetupDetail` | Öffentlich. Listenelement plus `description` nullable, `meetingPoint`, `host` (ausschließlich `displayName`), `level`, `topic`. Treffentexte sind öffentlich. Die UI weist darauf hin, dass Kontakt- oder andere private Daten dort keinen Platz haben. |
| `RegisteredAccount` | Privat für den Registrierungsvorgang. `id`, `displayName`, `createdAt`. |
| `SessionResponse` | Privat für Login/Restore. `account` (`id`, `displayName`), `sessionId`, `tokenType: Bearer`, `accessToken`, `accessTokenExpiresAt`, `sessionExpiresAt`. Cookie-Geheimnis nur im Set-Cookie beim Login. Die Sitzungs-ID ist ein Vergleichswert, kein Zugangsnachweis. |
| `OwnParticipation` | Privat. `meetupId`, `status`, `joinedAt` nullable. Der Client aktualisiert verfügbare Plätze über die öffentliche Ansicht. |

E-Mail, Geburtsdatum, Passwort, Hashes, Token-Digests und Allowlist- oder Limit-Interna fehlen in allen Body-Erfolgsantworten. Öffentliche Antworten enthalten keine Konto- oder Sitzungs-IDs und keine Teilnehmendenliste. Regeln für Anmeldung, Hashing und sensible Header stehen im [Sicherheitsentwurf](security.md).

## Fehlerformat und stabile Codes

Neue fachliche Fehler verwenden `application/problem+json`. Vorgesehene Felder sind `type` (stabiler URI je Code), `title` (allgemeine Kurzbeschreibung), `status` (identisch zum HTTP-Status), `code` (maschinenlesbar), `requestId` (gleich `X-Request-ID`), optional `detail` (feste datensparsame Beschreibung) und bei Feldfehlern optional `errors[]` mit `location`, `field` (JSON Pointer für die jeweilige Eingabequelle), `code` und `message`. `instance` ist optional und verwendet bei Ausgabe `urn:uuid:<requestId>`. Router- und Proxy-Sonderfälle richten sich nach den Konventionen oben. Felddetails wiederholen keine Eingabewerte. Die UI verzweigt anhand der Codes. Texte können lokalisiert werden. [RFC 9457](https://www.rfc-editor.org/rfc/rfc9457)

```json
{
  "type": "urn:stadtconnect:problem:validation-failed",
  "title": "Ungültige Eingabe",
  "status": 400,
  "code": "VALIDATION_FAILED",
  "requestId": "b3845492-9ec7-4a63-83a8-977c04a98ff0",
  "errors": [
    {"location": "body", "field": "/endsAt", "code": "END_NOT_AFTER_START", "message": "Das Ende muss nach dem Beginn liegen."}
  ]
}
```

Der Typ ergibt sich aus dem kleingeschriebenen, mit Bindestrichen getrennten Code hinter `urn:stadtconnect:problem:`. Die Codes sind nach Veröffentlichung Teil des Vertrags.

| Status | Stabile Codes und Bedingung |
|---|---|
| 400 | `MALFORMED_REQUEST` bei ungültigem JSON, doppelten Feldern oder unerwartetem Body. `VALIDATION_FAILED` bei gültig strukturierter Anfrage mit fehlerhaften Feldern, etwa Mindestalter, Domain, Ortsreferenz oder miteinander unvereinbaren Filtern. |
| 401 | `AUTH_INVALID_CREDENTIALS` beim Login, `SESSION_NOT_RESTORABLE` bei fehlendem, ungültigem, abgelaufenem oder widerrufenem Restore-Cookie, `AUTH_REQUIRED` bei fehlendem Bearer und `AUTH_INVALID_TOKEN` bei ungültigem, abgelaufenem oder widerrufenem Bearer. |
| 403 | `CSRF_REJECTED` bei fehlgeschlagenen Browservoraussetzungen, `HOST_WITHDRAWAL_FORBIDDEN` beim Host-Rückzug vor Start. |
| 404 | `MEETUP_NOT_FOUND` bei syntaktisch korrekter unbekannter Treffens-ID, sonst Routercode `NOT_FOUND` für die S1-Routenfamilie. |
| 405 | `METHOD_NOT_ALLOWED` bei nicht unterstützter Methode auf bekanntem S1-Pfad, mit `Allow`. |
| 409 | `EMAIL_ALREADY_REGISTERED`, `SESSION_LIMIT_REACHED`, `MEETUP_STARTED`, `ALREADY_JOINED` oder `MEETUP_FULL`. Anmeldedubletten und Sitzungsgrenze werden am zentralen persistierten Zustand entschieden. |
| 413 / 415 | `PAYLOAD_TOO_LARGE` oder `UNSUPPORTED_MEDIA_TYPE` für die JSON-Operationen. 413 gilt auch für übergroße unerwartete Bodies. |
| 429 | `RATE_LIMITED` oder `ACCESS_TOKEN_LIMIT_REACHED`, jeweils mit `Retry-After` in Sekunden. Das Bearer-Limit nennt die Restdauer bis zum frühesten freien Tokenplatz. |
| 500 / 503 | `INTERNAL_ERROR` oder `SERVICE_UNAVAILABLE` für vorübergehend nicht verfügbaren DB-/Limiter-/Hash-Dienst oder begrenzte Sperrwartezeit. Keine SQL- oder Infrastrukturdetails im Body. |

Feldcodes im Entwurf sind `REQUIRED`, `UNKNOWN_FIELD`, `INVALID_FORMAT`, `OUT_OF_RANGE`, `EMAIL_DOMAIN_NOT_ALLOWED`, `BIRTH_DATE_IN_FUTURE`, `MINIMUM_AGE_NOT_MET`, `PASSWORD_LENGTH_INVALID`, `PLACE_NOT_FOUND`, `CATEGORY_MISMATCH`, `START_NOT_IN_FUTURE`, `END_NOT_AFTER_START`, `DATE_FILTER_CONFLICT` und `INVALID_CURSOR`. Bei der Teilnahme haben 401 vor Fachprüfung, 404 bei unbekanntem Treffen, 409 bei Beginn, dann 403 für den Host-Rückzug bzw. 409 für Doppelbeitritt oder fehlende Kapazität Vorrang.

Jede 401 enthält eine zur Operation passende `WWW-Authenticate`-Challenge. Fachpfade und Logout verwenden `Bearer realm="stadtconnect"`, bei ungültigem Token zusätzlich `error="invalid_token"`. Der Entwurf verwendet für JSON-Login bzw. Cookie-Restore jeweils eine projektspezifische Challenge `StadtConnect-Credentials realm="stadtconnect"` bzw. `StadtConnect-Session realm="stadtconnect"`. Beide markieren das im Vertrag definierte Auth-Verfahren. [RFC 9110, Status 401](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.5.2) · [RFC 6750, WWW-Authenticate](https://www.rfc-editor.org/rfc/rfc6750#section-3)
