# S1 · Rust-Core und PostgreSQL-Entwurf

Konten, Sitzungen, das Treffens- und Teilnahmeschema, Gastabfragen und die atomare Treffensanlage sind umgesetzt. Beitritt und Rückzug folgen in S1.6.

## Core-Module und Ports

Die vorhandenen `core::domain`, `core::application` und `core::ports` bleiben der Einstieg. Katalogregel, `ListCatalogPlaces`, `ListPlaces` und `PlaceRepository` werden weiterverwendet.

| Pfad unter `src/backend/core/src/` | Inhalt |
|---|---|
| `domain/accounts.rs` (S1.2) | `UserId`, Anzeigename, normalisierte Hochschuladresse, Domainpolitik, Geburtsdatum und Altersprüfung, Passwortlängenregel. |
| `domain/sessions.rs` | `SessionId`, Sitzungsdauer, Ablauf und Obergrenze aktiver Sitzungen. Getrennte Typen für Bearer- und Restore-Digests schützen die Credential-Zuordnung. |
| `domain/meetups.rs` | `MeetupId`, Treffensart, Kategorie, Zeitintervall und Kapazität, Übereinstimmung von Treffensart und Ortskategorie, Berliner Datumsfenster. `PlaceId` nutzt die vorhandene Text-Identität des Katalogs. |
| `domain/participations.rs` | Host-Teilnahme, Beitritts- und Rückzugsentscheidung, Frist, freie Plätze, Duplikat- und Berechtigungsfehler. |
| `application/accounts.rs`, `application/sessions.rs` | Registrierung, Login, Sessionprüfung, Restore und Logout. Orchestrieren Eingabeprüfung, Hashing, gemeinsame Quoten und Persistenz. |
| `application/meetups.rs`, `application/participations.rs` | Gastabfragen, Anlage und eigene Teilnahme. Fachdaten und geprüfte Akteursidentität werden vor der Mutation zusammengeführt. |
| `ports/accounts.rs`, `ports/sessions.rs` | Eingehende Ports `RegisterAccount`, `LogIn`, `AuthenticateBearer`, `RestoreSession`, `LogOut`. Ausgehend `AccountRepository`, `PasswordHasher`, `TokenGenerator`, `SessionRepository`, `RateLimiter`. |
| `ports/meetups.rs`, `ports/participations.rs`, `ports/time.rs` | Eingehende Ports `ListMeetups`, `GetMeetup`, `CreateMeetup`, `JoinMeetup`, `WithdrawParticipation` und für den privaten UI-Status `GetOwnParticipation`. Ausgehend schmale Treffens- und Teilnahme-Leseports, vorhandener Katalogzugriff mit gezieltem ID-Lesen und `Clock`. |

Schreibports bieten use-case-bezogene Transaktionsgrenzen. Eine scoped Unit of Work stellt nötige Repo-Operationen und die Transaktionsuhr bereit. Core-Prüfungen laufen beim zusammengesetzten Laden und Schreiben unter den erforderlichen Sperren. Kein Port liefert SQLx-Transaktionen, Axum-Extractor, Statuscodes, Cookies oder SQLSTATE-Werte. Adapter klassifizieren technische Fehler und dokumentierte Constraints zu typisierten Fehlern. Der Server verdrahtet Adapter und Anwendungsfälle. HTTP hält getrennte private und öffentliche DTOs. Getrennte `tests.rs`-Dateien enthalten Fachfälle mit fester Uhr und Port-Fakes. Die konkrete IANA-Zeitbibliothek und ihr Updatepfad werden nach Prüfung der Phase-0.7-Abhängigkeitsbefunde gewählt.

`CreateMeetup` ist der eingehende Port für die Anlage. `CreateMeetups` validiert die Eingabe und ruft `MeetupWriter` mit der authentifizierten Identität auf. `MeetupWriteLimiter` reserviert das kontobezogene Budget im HTTP-Pfad.

## Schema

Alle Felder sind `NOT NULL`, sofern ausdrücklich nullable. UUIDs sind zufällig generiert. `timestamptz` speichert Instants mit PostgreSQL-Mikrosekundenpräzision. Zeiten und Datumsfelder sind endlich. Textlängen entsprechen den vereinbarten API-Grenzen. Whitespace wird für fachliche Textfelder vor der Persistenz nach der API-Regel geprüft.

| Tabelle | Felder und Datentypen | Schlüssel und Constraints |
|---|---|---|
| `users` (S1.2) | `id uuid`, `display_name text`, `email_normalized text`, `birth_date date`, `password_hash text`, `created_at timestamptz` | PK `id`. UNIQUE `email_normalized` mit deterministischer, bytegenauer Vergleichssemantik für kanonisches ASCII. CHECKs für Anzeigenamen mit 1–80 Zeichen nach Trim, E-Mails mit 3–254 Byte, endliche Geburts- und Erstellungsdaten und nicht leere Hashes. Adressformat, Domain, PHC und Alter prüft die Anwendung. S5 kann ein Bestätigungsfeld ergänzen. |
| `sessions` | `id uuid`, `user_id uuid`, `restore_token_hash bytea`, `created_at timestamptz`, `expires_at timestamptz` | PK `id`. FK `user_id → users.id ON DELETE CASCADE`. UNIQUE `restore_token_hash`, Hashlänge 32 Byte. CHECK `expires_at = created_at + interval '24 hours'`. Index `(user_id, expires_at)` für aktive Sitzungen, `(expires_at)` für Cleanup. Delete ist Widerruf. |
| `session_access_tokens` | `token_hash bytea`, `session_id uuid`, `issued_at timestamptz`, `expires_at timestamptz` | PK `token_hash`, Hashlänge 32 Byte. FK `session_id → sessions.id ON DELETE CASCADE`. CHECK `issued_at < expires_at` und maximal zehn Minuten. Indizes `(session_id, expires_at)` und `(expires_at)`. Das Minimum aus Bearer-Dauer und Sitzungsende wird bei Ausgabe unter Sperre angewandt. Die Prüfung kontrolliert bei jeder Nutzung beide Ablaufwerte. |
| `meetups` | `id uuid`, `host_id uuid`, `place_id text`, `kind text`, `category text`, `title text`, `description text NULL`, `starts_at timestamptz`, `ends_at timestamptz NULL`, `meeting_point text`, `max_participants smallint`, `level text NULL`, `topic text NULL`, `created_at timestamptz` | PK `id`. FK `host_id → users.id ON DELETE RESTRICT`, `place_id → places.id ON DELETE RESTRICT`. CHECKs für `kind IN ('sport','study')`, 2–50 Plätze, `starts_at > created_at`, `ends_at IS NULL OR ends_at > starts_at` und Textgrenzen aus Vertrag. CHECK für Sportniveau und Lernpflichtfeld mit explizitem `IS NOT NULL` bei Pflichtwerten, Kategorie passend zur Art. Die Zugehörigkeit zu `places.categories` prüft die Anwendung. Der Bezirk kommt aus `places.district`. Indizes `(starts_at, id)`, `(place_id)`, `(host_id)`. |
| `participations` | `meetup_id uuid`, `user_id uuid`, `joined_at timestamptz` | PK `(meetup_id, user_id)`. FK `meetup_id → meetups.id ON DELETE CASCADE`, `user_id → users.id ON DELETE RESTRICT`. Index `(user_id, meetup_id)`. Jede Zeile bestätigt einen Platz. Ergänzend erst nach beiden Tabellendefinitionen FK `meetups(id, host_id) → participations(meetup_id, user_id) ON DELETE NO ACTION DEFERRABLE INITIALLY DEFERRED`, damit beim Commit jedes Treffen die eigene Host-Teilnahme enthält. |
| `rate_limit_buckets` (S1.2) | `scope text`, `key_digest bytea`, `window_started_at timestamptz`, `expires_at timestamptz`, `used integer` | Zentraler Limiter für Registrierung, Login und Restore. PK `(scope, key_digest, window_started_at)`. CHECKs für bekannte Scopes, 32-Byte-Schlüssel, `used > 0` und Ablauf nach Fensterbeginn. Index `(expires_at)`. Atomare Reservierung mit parametergebundenem UPSERT und Quotenbedingung. |

Die zusammengesetzte Host-Referenz schützt auch vor versehentlicher Löschung des Hosts durch einen Schreibfehler im Adapter. Kapazität und Sitzungsanzahl betreffen mehrere Zeilen. Sie werden über die folgenden Transaktionen durchgesetzt. Aufbewahrung und Löschung werden für den späteren personenbezogenen Betrieb mit S5 abgestimmt. Abgelaufene Auth-Zeilen und Limit-Buckets werden in begrenzten, konkurrenzsicheren Batches bereinigt. Ihre Wirksamkeit endet unabhängig vom Cleanup bei Ablauf.

## Transaktionen und Zeit

- Für ein neues Treffen authentifizierte Sitzung sperren und revalidieren. Katalogort und Kategorie prüfen. Start gegen die frische DB-Zeit prüfen. Treffen und Host-Teilnahme in derselben Transaktion anlegen. Ein Fehler oder eine fehlende Host-Zeile rollt beides zurück. Ausgabe erst nach Commit.
- Beitritt oder Rückzug verwenden `READ COMMITTED`. In globaler Reihenfolge zuerst Sessionzeile, dann die betroffene Treffenszeile per `SELECT … FOR UPDATE` sperren. Während des Haltens beider Sperren in einem nachfolgenden Statement Zustand und aktuelle DB-Zeit (`clock_timestamp()`) abfragen. `CURRENT_TIMESTAMP`/Transaktionsstart kann nach Sperrwartezeit veraltet sein. Ab diesem Zeitpunkt entscheidet der Core über Ablauf, Frist, Host-Rückzug, Doppelbeitritt und freie Plätze. In S1 erfolgt kein Netz-I/O in dieser Transaktion. [PostgreSQL Zeitfunktionen](https://www.postgresql.org/docs/17/functions-datetime.html)
- Die Teilnehmerzahl aus `participations` in einem neuen Statement nach Treffenssperre lesen. Der zweite Schreiber auf den letzten Platz sieht damit den Commit des ersten und erhält `409 MEETUP_FULL`. Ein vorhandenes Teilnahme-Tupel hat bei einem zweiten Beitritt Vorrang vor der Vollmeldung. Bei begonnenem Treffen prüft der Entwurf die Zeitgrenze vor dem Teilnahmezustand. Beim Rückzug einer fremden Identität gibt der API-Pfad keine Auswahl dieser Identität her. Der Host-Rückzug vor Start erhält `403 HOST_WITHDRAWAL_FORBIDDEN`.
- Sitzungsanlage serialisiert über die Kontozeile. Nach Sperrerwerb aktive Sitzungen in einem separaten Statement zu frischer DB-Zeit zählen und bei Platz einfügen. Restore serialisiert die Ausgabe von Bearern über die Elternsitzung. Logout, Restore und Fachschreiben greifen bei gemeinsamem Sitzungsbezug in derselben Sperrordnung zu. Nach der Prüfung unter Sperre gilt eine zuvor linearisierte Mutation auch bei späterer Antwortübertragung.
- Listen lesen Treffendaten und Platzanzahl in einem konsistenten Statement-Snapshot. Alle kapazitätsverändernden Folgeslices verwenden dieselbe Treffenssperre. Bei Sperrzeitlimit, DB-Verlust oder nicht sicher feststellbarem Commit liefert der Adapter 503. Ein Retry nach unbekanntem Commit wird nicht automatisch als neuer Schreibvorgang ausgeführt. Der Client kann den Zustand gezielt neu laden. [PostgreSQL Isolation](https://www.postgresql.org/docs/17/transaction-iso.html) · [PostgreSQL Sperren](https://www.postgresql.org/docs/17/explicit-locking.html)

## Rollen und Startreihenfolge

### S1.2 umgesetzte Rechte

| Identität | Rechte im dedizierten lokalen Stack |
|---|---|
| Bootstrap (`POSTGRES_USER`, bisheriger initialer DB-Nutzer) | DB-Eigentümer und Superuser. PostgreSQL-Entrypoint, DB-Healthcheck und der Dienst `provision` nutzen diese Identität. Provisioning führt Rollen- und Ownership-Übernahme transaktional aus. |
| `stadtconnect_owner` | `NOLOGIN`, Eigentümer von `public`, `places`, `_sqlx_migrations`, `users` und `rate_limit_buckets`. Keine administrativen Rollenattribute. |
| `stadtconnect_migrator` | `CONNECT`, `SET ROLE stadtconnect_owner` ohne Vererbung oder Weitergaberecht. SQLx-Migrationen, Schema-DDL, explizite Grants und Katalog-Seed laufen im Init-Dienst `migrate`. |
| `stadtconnect_app` | `CONNECT`, `USAGE` auf `public`, `SELECT` auf `places`, `INSERT` auf `users`. Auf `rate_limit_buckets` gelten `SELECT`, `INSERT`, `DELETE` und `UPDATE (used)`. |

`PUBLIC` verliert die Standardrechte auf der Projektdatenbank einschließlich `TEMP` und auf `public`. Der App-User kann keine andere Projektrolle übernehmen, keine Tabellen anlegen oder ändern und die SQLx-Historie nicht lesen. Die App fügt Konten mit parametrisiertem INSERT ein. Der benannte Unique-Constraint liefert bei einer normalisierten Dublette SQLSTATE `23505`. Die Zuordnung zu 409 benötigt kein Leserecht auf `users`. Identische Erstbefüllung, Historienerhalt, Upgrade und Neuinstallation werden mit isoliertem PostgreSQL geprüft. [Ist-Architektur](../../current/README.md#initialisierung-und-laufzeit)

### S1.3 umgesetzte Rechte

`0004_create_sessions.sql` legt beide Sitzungstabellen an. `0005_extend_auth_rate_limit_scopes.sql` ergänzt die Login- und Restore-Scopes des vorhandenen Quoten-Limiters. Die Migrationen 1–3 und ihre Prüfsummen bleiben erhalten. Der App-Pool setzt `READ COMMITTED`, damit Folgeabfragen unter den Sperren die vorausgegangenen Commits sehen. Die Ablaufentscheidung nutzt in PostgreSQL beim Schreiben `clock_timestamp()` nach dem Erwerb der jeweiligen Zeilensperre. Der Bearer-Lesezugriff prüft beide Ablaufzeiten in einem einzigen Statement-Snapshot. Integrationstests injizieren die Uhr in den Adapter.

| Objekt | App-Rechte nach S1.3 | Verwendung |
|---|---|---|
| `places` | `SELECT` | Katalog. |
| `users` | `INSERT`, `SELECT (id, display_name, email_normalized, password_hash)`, `UPDATE (password_hash)` | Registrierung, Zugangsdaten, Kontozeilensperre und bedingter Rehash. Geburtsdatum und Kontoerstellungszeit sind für den App-Benutzer auf dem Leseweg gesperrt. |
| `sessions` | `SELECT, INSERT, DELETE`, `UPDATE (expires_at)` | Erstellen, prüfen, widerrufen und bereinigen. PostgreSQL verlangt für `FOR NO KEY UPDATE` ein spaltenbezogenes Update-Recht. Der feste 24-Stunden-Constraint verhindert eine isolierte Änderung des Ablaufzeitpunkts. |
| `session_access_tokens` | `SELECT, INSERT, DELETE` | Bearer prüfen, ausgeben und abräumen. Logout entfernt die Zeilen per FK-Kaskade. |
| `rate_limit_buckets` | `SELECT, INSERT, DELETE`, `UPDATE (used)` | Quotenreservierung und Cleanup. |

Bootstrap, Owner und Migrator behalten ihre getrennten Funktionen. Der Owner besitzt beide neuen Tabellen. Die App erhält weder Schema-DDL, `TRUNCATE`, Zugriff auf SQLx-Historie, Rollenmitgliedschaften, Rechteweitergabe noch Schreibrechte am Ortskatalog. Abgelaufene Sitzungen zählen sofort aus der Kapazität heraus. Der Worker löscht je Minute bis zu 100 abgelaufene Elternzeilen mit `SKIP LOCKED` und bis zu 500 abgelaufene Bearer separat. Restore bereinigt seine eigene Bearer-Historie und prüft die Obergrenze von 32 in derselben Transaktion.

### S1.4 umgesetzte Rechte

`stadtconnect_owner` besitzt die beiden Treffens- und Teilnahmetabellen. `stadtconnect_app` liest aus `meetups` die für Filter, Projektion und Host-Join benötigten Spalten. Auf `participations` hat die App nur `SELECT (meetup_id)` für die Zählung. Der App-Rolle fehlen Schreibrechte auf beiden Tabellen. Die bestehenden Quotenrechte decken die neuen Gast-Scopes ab.

### S1.5 umgesetzte Rechte

`grants.sql` ergänzt ausschließlich spaltenbezogene `INSERT`-Rechte auf die 14 geschriebenen Spalten von `meetups` und auf `participations (meetup_id, user_id, joined_at)`. Die bestehenden Leserechte liefern das öffentliche Detail aus der Transaktion. `UPDATE`, `DELETE` und `TRUNCATE` auf beiden Tabellen bleiben gesperrt. Die Sitzungssperre verwendet das bestehende Recht auf `sessions.expires_at`. Migration 8 erweitert den Scope-Constraint der Quoten um `meetup-write-account`. Readiness prüft die neuen Grants.

### Rechteentwurf für die Folgepakete

| Identität | Rechte im Entwurf |
|---|---|
| Bootstrap/Provisioning | Erstellt bzw. übernimmt die projektspezifische Datenbank, Eigentümer- und Login-Rollen. Eigentumsübergabe und Einschränkung von Default-Privilegien bei bestehendem Foundation-Volume. Bei einem lokalen Image-Initialnutzer verbleiben administrative Zugangsdaten ausschließlich im Provisioning. Die Rolle wird im laufenden App- und Migrationsdienst nicht verwendet. |
| `stadtconnect_owner` | `NOLOGIN`, Eigentümer des Anwendungsschemas und der Anwendungstabellen. Kein Superuser, kein `CREATEROLE`, `CREATEDB`, `REPLICATION` oder `BYPASSRLS`. |
| `stadtconnect_migrator` | `LOGIN`, Datenbank-`CONNECT`, gezieltes `SET ROLE stadtconnect_owner`. SQLx-Migrationen, Schema-DDL, Pflege der Migrationshistorie, Seeding und explizite Grants über die Owner-Rolle. Ausschließlich im einmaligen Init-Dienst bzw. im autorisierten Release-Job. |
| `stadtconnect_app` | `LOGIN`, Datenbank-`CONNECT`, Schema-`USAGE`, `SELECT` auf `places`. Für `users` gelten SELECT und INSERT sowie UPDATE ausschließlich auf `password_hash`. Für `sessions` und `session_access_tokens` gelten SELECT, INSERT und DELETE für Ablauf bzw. Widerruf. Für `meetups` gelten SELECT und INSERT. Für `participations` gelten SELECT, INSERT und DELETE. Für `rate_limit_buckets` gelten SELECT, INSERT, UPDATE der Zähler und DELETE für Cleanup. Keine Eigentümer-Mitgliedschaft, DDL, `TRUNCATE`, `GRANT OPTION`, Migrationshistorie, Katalogschreibrechte oder administrativen Attribute. |

Für `SELECT … FOR UPDATE` verlangt PostgreSQL zusätzlich UPDATE-Recht auf mindestens einer Spalte. Vorschlag sind für den Prototyp der Rollenprüfung enge Grants auf `sessions.expires_at` und `meetups.title` sowie das ohnehin benötigte `users.password_hash`. Der 24-Stunden-Constraint verhindert eine isolierte Verlängerung der Session. Der Anwendungspfad verwendet kein Titel-Update in S1. Falls selbst dieser Spaltengrant unerwünscht ist, muss S1.2 eine eng begrenzte Sperrschnittstelle mit festem `search_path` oder eine transaktionsgebundene alternative Sperre prüfen. Host- und Kapazitätsentscheidungen bleiben unabhängig davon im Core. [PostgreSQL Privilegien](https://www.postgresql.org/docs/17/ddl-priv.html)

1. Provisioning führt die Rollen- und Ownership-Übernahme einmalig bzw. wiederholbar unter eigener DB-Konfiguration durch. Vorschlag für die bestehende Projekt-DB ist die Weiterverwendung von `public` als dediziertem Anwendungsschema. Bootstrap überträgt das Schema und bestehende App-Objekte an den Schema-Owner. Bestehende `places`-Daten und `_sqlx_migrations` bleiben erhalten. Die bestehende Migration und ihre Prüfsumme bleiben identisch. Expliziter Schema-`search_path` ohne durch App oder `PUBLIC` beschreibbare Schemas. Überflüssige `PUBLIC`-Rechte auf Anwendungsschema und Projekt-DB einschließlich `TEMP` werden entzogen. UUIDs vermeiden Sequenzrechte.
2. Separater Init-Dienst bei lokalem `docker compose up`. Nach DB-Healthcheck setzt er mit Migrationszugang SQLx-Migrationen unter der vorhandenen Advisory-Sperre um und ergänzt die 25 geprüften Orte idempotent. Nur der Init-Dienst erhält dieses Secret. Ein späterer Release-Job übernimmt dieselbe Rolle. Ein Fehlschlag verhindert die Freigabe neuer App-Replikate. Fehlende Grants oder inkompatible Schemaversionen sollen bei Start/Readiness aus DoS-sparsamem Schema-/Rechteprobe-Pfad auffallen, ohne Zugriff auf SQLx-Historie.
3. Backend erhält ausschließlich App-Zugang, öffnet den Listener nach erfolgreichem Init und prüft Readiness mit App-Rechten. Bestehende Katalog-Kompatibilität, erneuter Start, fehlgeschlagene Migrationen sowie Upgrade am erhaltenen Phase-0-Bestand werden mit temporären Testdatenbanken geprüft. Die lokale Testumgebung bleibt vom späteren öffentlich erreichbaren Betrieb und dessen Secrets, TLS und Backups getrennt.
