# Technische Gesamtprüfung Phase 0.7

Geprüft am 5. Dezember 2026 auf Linux/AMD64. Ausgangspunkt war der saubere Branch `feat/backend-foundation` bei `e67ba25`. Die sechs Foundation-Commits wurden gegen den Vorgängerstand `6be87da` geprüft. Die Abnahme bezieht sich auf den Arbeitsbaum mit den Korrekturen dieser Phase.

## 1. Gesamtbewertung

Die Foundation liefert den persistenten Katalog, den dokumentierten REST-Leseweg und eine lokal prüfbare Drei-Dienste-Umgebung. Der Prototyp verwendet weiterhin lokalen Anwendungszustand. Die fachliche Abnahme von Konten, Treffen und Teilnahmen beginnt mit S1.

**Phase 0 ist für den lokalen Entwicklungseinsatz abnahmefähig.** Die geprüfte Foundation trägt den Einstieg in S1 mit synthetischen Testdaten. Die Klärung des historischen CARTO-Schlüssels und der Schutz personenbezogener Daten betreffen den weiteren Betriebsumfang.

## 2. Unabhängiger Code-Review

| Prüfbereich | Quellcodebefund |
|---|---|
| Rust-Workspace | Cargo-Resolver 3, Edition 2024 und eingecheckte Lockdatei. `--locked` sichert die Auflösung in Build und Tests. Der Server verdrahtet den Anwendungsfall mit HTTP und Persistenz. |
| Datenbank | SQLx bettet Migration 0001 ein. Neue Migrationen werden über `build.rs` beim nächsten Build erkannt. Die Migration definiert Primärschlüssel, Wertebereiche, Pflichtfelder, gültige Quellzeitpunkte und JSONB-Strukturen. |
| Seed und Parallelität | Vor dem Schreiben prüft der Core Anzahl, Eindeutigkeit und Realstatus. Ein gebundenes JSON-Argument, ein SQL-Statement, sortierte IDs und `ON CONFLICT (id) DO NOTHING` erlauben atomare parallele Befüllung. Der Import ergänzt fehlende IDs und bewahrt vorhandene Zeilen. |
| 25 Orte | Der Code bindet `StadtConnect/data/catalog.json` ein. Der Integrationstest vergleicht jeden Eintrag feldweise mit dem sortierten Original, einschließlich Zusatzfeldern, Leerwerten, Geometrie und Quellenbezug. Der Bestand umfasst 7 Orte in Lindenhof, 10 in Neckarau und 8 in Rheinau. |
| REST und Fehlerbehandlung | Axum implementiert vier registrierte Pfade mit GET und HEAD. `/api/places` liefert ein JSON-Array, bei internen Lesefehlern `500` und bei DB-Verlust oder Zeitlimit `503`. `/health` bleibt vom DB-Zustand unabhängig. `/ready` prüft DB-Erreichbarkeit in höchstens drei Sekunden. Standardfälle `404` und `405` erhalten im Backend eine eigene Request-ID. |
| Nginx und Compose | Explizite Asset-Liste im Frontend-Image, dynamische Backend-Auflösung per Docker-DNS, `/api/` als fachlicher Proxy-Pfad und interner DB-Netzabschnitt. Der Host-Port bindet an Loopback. Die Frontend-Probe liest eine statische Datei und das Backend nutzt seine DB-Readiness. |
| Telemetrie | JSON-Logging mit gefilterten Targets, UUID-v4 pro Axum-Anfrage, feste HTTP-Methoden- und Routenlabels. Die Prometheus-Zähler und Histogramme liegen pro Prozess. Der Proxy erfasst jetzt datensparsam seine `5xx`. |
| Dev-Container und Makefile | Lockdateien, festgelegte Werkzeuge, Debian-Snapshot und getrennte, gezielt adressierte Docker-Dienste. Make nutzt bestehende Cargo-, npm- und Compose-Befehle. Die internen Ziele `rust-tests`, `node-tests`, `python-tests`, `browser-tests` und `compose-e2e-tests` laufen über die Sammelziele. |
| Git und KI-Harness | `AGENTS.md` verweist auf FR, Architektur, OpenAPI, Plan, Coverage-Gate und Review-Checkliste. Pinning, Ignore-Regeln und die 13 erreichbaren Commits wurden geprüft. Die Randbedingungen erwähnen eine Branch-Namenskonvention, die in `AGENTS.md` aktuell ohne Formatvorgabe bleibt. |

Quellen für den Abgleich. [Ist-Architektur](../doc/current/README.md) · [Soll-Ist-Abgleich](../doc/current/target-comparison.md) · [arc42-Zielarchitektur](../doc/target/README.md) · [Anforderungen](../requirements/functional-requirements.md) · [Slice-Plan](../plan/slices.md) · [Review-Checkliste](review-checklist.md)

## 3. Festgestellte Probleme nach Schweregrad

| Schwere | Feststellung | Behandlung |
|---|---|---|
| Hoch | Ein CARTO-Basemaps-Schlüssel stand im ausgelieferten JavaScript und in drei erreichbaren historischen Commits. Alle drei Treffer betreffen denselben Schlüssel. | Fest eingebetteten Wert entfernt. Die Betreiberentscheidung über den historischen Schlüssel bleibt offen. |
| Hoch | Die eingesetzten Alpine-Pakete der drei Laufzeit-Images hatten bekannte behebbare Schwachstellen. Die alte Docker-Engine im privilegierten Dev-Dienst lag vor zusätzlichen Sicherheitskorrekturen. | Alpine-Patches in den Image-Builds und Wechsel der Dev-Docker-Komponenten auf 29.10.1. Nachscan und Laufzeitprüfung siehe unten. |
| Mittel | Der Nginx-Proxy verwarf die einzigen requestbezogenen Hinweise auf Fehler vor Axum. | Bedingtes JSON-Log für `5xx` am API-Proxy mit festem Dienstkürzel und Laufzeiten ergänzt. |
| Mittel | Der S1-Plan verschob den Muss-Schnellfilter „Heute“ aus FR-02 nach S4. | S1 enthält nun FR-02 vollständig. Zielvertrag, Laufzeitsicht und Testmatrix stimmen damit überein. |
| Niedrig | Git und Docker-Kontext behandelten gebräuchliche lokale Zugangsdatenpfade uneinheitlich. | Git-Ignore um Cargo-Credentials, SSH, `.netrc`, `.pgpass` und `secrets/` ergänzt. |
| Fachlich zugeordnet | Fehlerhaftes iCalendar-Semikolon-Escaping und unzuverlässiger externer Overpass-Dienst. | Kalenderexport in S4, Import in S6. Die [bekannten Fehler](known-issues.md) enthalten die Reproduktion und Slice-Zuordnung. |

## 4. Korrekturen

- Nginx protokolliert am API-Proxy finalen Status, Upstream-Status und Sekundenwerte für Verbindungs-, Header- und Antwortzeiten. Ein DB-bedingtes `503` erreicht Nginx mit Upstream-Headern. Ein reiner Proxyfehler ohne Upstream-Header ist im Test und im Betrieb daran erkennbar. Pfad, Query, Client-IP, Host, Header, Nutzdaten und Upstream-Adresse gehören nicht zu den Ereignisfeldern. [NGINX-Protokollformat](https://nginx.org/en/docs/http/ngx_http_log_module.html)
- Die vorhandene Kartenansicht lädt einen explizit für den Browser vorgesehenen, optionalen CARTO-Schlüssel aus Compose. Nginx erzeugt das kleine Konfigurationsskript beim Start unprivilegiert im `/tmp`-tmpfs, akzeptiert nur URL-sichere Zeichen und liefert das Skript mit `Cache-Control: no-store` aus. Ohne Schlüssel kann CARTO ein Wasserzeichen anzeigen. Das Layout und der Kachelstil sind unverändert. [CARTO-Basemaps-Schlüssel](https://carto.com/basemaps/apikey/)
- Die Laufzeit-Images beziehen Alpine-Updates der zum Basisimage gehörenden Distributionslinie. Die Dev-Installation verwendet die gepinnten Docker-29-Images. Der klassische Image-Store im dedizierten Dev-Volume bleibt für die vorhandene Storage-Struktur konfiguriert. [Docker-Sicherheitskorrekturen in 29.10.1](https://docs.docker.com/engine/release-notes/29/#29101)
- Der Compose-Smoke-Test verifiziert Kartenabrufe mit einem rein synthetischen Schlüssel. Die Betriebsregression prüft zusätzlich private Pfade, beide unveröffentlichten Dienste, Proxyfehler und das Ausbleiben synthetischer Anfrageinhalte in den Logs.

## 5. Dateien

| Bereich | Geänderte Dateien | Neue Dateien |
|---|---|---|
| Laufzeit und Dev | `.env.example`, `.gitignore`, `.devcontainer/Dockerfile`, `.devcontainer/compose.yaml`, `compose.yaml`, `Makefile`, `src/backend/Dockerfile` | `.devcontainer/Dockerfile.dind`, `src/backend/Dockerfile.postgres` |
| Frontend und Proxy | `StadtConnect/Dockerfile`, `StadtConnect/nginx.conf`, `StadtConnect/index.html`, `StadtConnect/app.js` | `StadtConnect/docker/map-config.sh`, `StadtConnect/map-config.js` |
| Prüfungen | `scripts/test-compose.sh`, `scripts/test-observability.py`, `StadtConnect/tests/compose-smoke.cjs`, `StadtConnect/tests/real-browser.cjs`, `StadtConnect/tests/live-services.mjs` | – |
| Dokumentation und Planung | `README.md`, `doc/current/README.md`, `doc/current/target-comparison.md`, `doc/target/README.md`, `doc/target/05-building-block-view.md`, `doc/target/06-runtime-view.md`, `doc/target/11-risks.md`, `plan/slices.md`, `testing/README.md`, `testing/requirements.md` | Dieser Bericht |

## 6. Sicherheitsprüfung

| Gegenstand | Einordnung und Nachweis |
|---|---|
| Repository, Historie und Images | Gitleaks 8.30.1 mit vollständiger Redigierung über alle erreichbaren Refs und anschließend über den aktuellen nicht ignorierten Arbeitsbaum. Drei historische CARTO-Stellen, ein Schlüssel. Laufzeit-Schlüssel werden separat konfiguriert. Das Repo verwendet für PostgreSQL Laufzeitkonfiguration. Restriktionen, aktive Gültigkeit und etwaige bisherige Nutzung des historischen Schlüssels sind nur im Anbieterkonto prüfbar. |
| SQL-Injection | Produktive Lese- und Readiness-Abfragen sind statisch. Der Katalog wird über einen SQLx-Parameter gebunden. Die formatierte Schema-DDL in der Integration setzt ausschließlich einen pro Test aus Prozess-ID und Epochennanosekunden generierten Bezeichner ein. Online-Angriffstests gehörten nicht zur Prüfung. |
| Oberfläche und Datenpfade | Die Compose-HTTP-Probe prüft öffentliche Assets, den API-Katalog und die Unerreichbarkeit interner Betriebsendpunkte sowie von Git-, Konfigurations-, Test- und Backend-Dateien. Die Python-Vorschau dient lokal und bindet an Loopback. Ihre statische Dateiwurzel ist breiter als die explizite Nginx-Asset-Liste. |
| Datenbank und Betriebsidentitäten | HTTP und `sslmode=disable` sind lokale Einstellungen. Das Backend nutzt im Standardstack den PostgreSQL-Initialbenutzer. Docker-Administratoren können die Laufzeitumgebung einsehen. Für personenbezogene Daten und einen öffentlichen Betrieb bleiben getrennte Bootstrap-/Migrations-/App-Rollen, TLS und Secret-Verteilung erforderlich. |
| Container- und Docker-Rechte | Frontend und Backend laufen unprivilegiert, mit schreibgeschütztem Root-Dateisystem, ohne Linux-Capabilities und mit `no-new-privileges`. PostgreSQL startet den DB-Prozess nach dem Entrypoint als PostgreSQL-Benutzer. Der unprivilegierte Workspace erreicht den eigenen, privilegierten Docker-Dienst per Gruppen-Socket. Das Socket-Volume ist kein Host-Socket. Ein Prozess mit Socket-Zugriff kann den inneren Dienst vollständig steuern. Die Kernel- und Host-Engine-Sicherheit bleibt eine Umgebungsgrenze. |
| Datenschutz und Ressourcen | Synthetische Werte in Pfad, Query, Headern, Cookie und Payload werden mit Log und Metriken verglichen. Metriken behalten feste Labels. Liveness, Readiness und Scrapes werden mitgezählt. Eine spätere öffentliche Bereitstellung braucht Limits für Login, Hash-Arbeit, Requests, Katalogwachstum und Logaufkommen. |
| Authentifizierung und PII | Die Foundation hält Demo-Profile im Browser-Prototyp und enthält in PostgreSQL ausschließlich den realen Ortsdatensatztyp. Für S1 sind enge DTOs, Autorisierung im Anwendungsfall, widerrufbare Sessions, Schutz vor Massenzugriffen und Datensparsamkeit im Browser vorgesehen. Die Freigabeliste ist ohne FR-21 eine Prüfung der Adresseingabe. |

### Abhängigkeits- und Image-Prüfungen

- `cargo-audit 0.22.1` gegen RustSec bei `7720381ba9643c278c87f0a39c94c5e129d1522d` meldet `RUSTSEC-2026-0459` für `libsqlite3-sys` und `RUSTSEC-2023-0071` für `rsa` in der Lockdatei. Beide sind über optionale SQLx-Treiber enthalten. Der aktive PostgreSQL-Workspace-Baum für normale, Build- und Testabhängigkeiten enthält beide Pakete nicht. `chrono` erhält den Wartungshinweis `RUSTSEC-2026-0543`. Das ist bei den S1-Zeitregeln und vor einer Abhängigkeitsentscheidung zu berücksichtigen. [RustSec Advisory Database](https://github.com/RustSec/advisory-db)
- `npm audit` ergibt für Playwright und Playwright Core null Treffer. Manuell gebündelte Bibliotheken gehören zu einer eigenen Versionsprüfung. Die Versionsprüfung von Leaflet 1.9.4, Leaflet.markercluster 1.5.3 und Proj4 2.22.0 mit einer temporären npm-Lockdatei ergibt ebenfalls null Treffer. Sie bewertet die Paketversionen. Proj4 gehört zum lokalen Geodatenwerkzeug.
- Trivy 0.77.0, DB-Stand 2026-12-05 13:13 UTC. Ausgangsstand in den OS-Paketen **7 High** im Alpine-Backend, **7 High** in Nginx, **14 High** in PostgreSQL, **74 High / 6 Critical** im alten DinD. Die Zahlen zählen Paket/Advisory-Zuordnungen. Für Nginx 1.30.8 und PostgreSQL 17.12 wurden zusätzlich die Herstellerhinweise für die jeweiligen Programmversionen geprüft. Die nachgeprüften Alpine-OS-Pakete in den korrigierten Laufzeit-Images und im neuen DinD ergeben null Treffer. Der Scan statischer Programme identifizierte zusätzlich den vorgelagerten PostgreSQL-Starthelfer `gosu` mit 25 High und einem Critical aus der eingebetteten Go-Laufzeit. Der PostgreSQL-Entrypoint verwendet für seinen Aufruf von `gosu postgres …` die kompatible Alpine-Implementierung `su-exec`; der Nachscan des finalen PostgreSQL-Images enthält weder Go-Binärtreffer noch Alpine-OS-Treffer. Im neuen DinD bleiben 12 High-Zuordnungen aus eingebetteten Go-Modulen in `ctr`, `containerd-shim-runc-v2`, `runc`, Buildx und Compose. `dockerd` erhält im Go-Scan einen Medium- und einen Unknown-Treffer. Die Workspace-CLI übernimmt die Compose- und Buildx-Plugins aus derselben Image-Version. Die Modulbefunde belegen keine Nutzung des betroffenen Codepfads durch StadtConnect. Der Dev-Dienst bleibt auf vertrauenswürdige Projekte und Images beschränkt. [Trivy-Auswertungsgrenzen](https://trivy.dev/docs/latest/scanner/vulnerability/) · [NGINX-Sicherheitshinweise](https://nginx.org/en/security_advisories.html) · [PostgreSQL-Sicherheitshinweise](https://www.postgresql.org/support/security/)
- Der Debian-Workspace-Scan auf dem festgelegten Paketstand meldet 412 High und 6 Critical ohne im Scan ausgewiesene Fixversion in Debian 13. Zu den Critical-Zuordnungen zählen `libxml2` und `libxml2-dev` für dieselbe CVE, Kernel-UAPI-Header und der SSH-Client. Die Header repräsentieren keinen laufenden Container-Kernel. Debian bewertet `CVE-2026-6653` in Trixie als Minor ohne Security-Update. Erreichbarkeit aus den getesteten StadtConnect-Abläufen ist für diese Treffer nicht belegt. Der Workspace ist Entwicklungsumgebung und im Laufzeit-Stack fehlt sein Paketbestand. [Debian Security Tracker für CVE-2026-6653](https://security-tracker.debian.org/tracker/CVE-2026-6653)

## 7. Architekturkonformität

Die Richtung ist `server → adapters → core` sowie `server → core`. Innerhalb des Core importiert die Anwendung Ports und Domäne, und die Ports beschreiben Domänenwerte. Der Core hängt im Produktivbuild von Chrono und Serde JSON ab. Tokio ist dort eine Testabhängigkeit. Axum und SQLx sind im Adapter-Crate. HTTP ruft `ListPlaces` auf. Der PostgreSQL-Adapter implementiert `PlaceRepository`. Der Server injiziert den Use Case und das technische Readiness-Callback. Die Additionen zu Docker, Nginx und Kartenkonfiguration lassen diese Richtung unberührt.

Die Migration und der Einmalimport sind Adapter-Aufgaben. Die Leseentscheidung und Seed-Regel sind im Core. Der Seed ist deterministisch, und die einzige fachliche Tabelle in einer frischen DB ist `places`. Die OpenAPI-Operationen und die DTOs stimmen für den geprüften Katalog und die Fehlerfälle überein. Proxy- und statische Routen gehören zur Deployment-Sicht und liegen außerhalb des Axum-Vertrags.

## 8. Anforderungsstatus

**Erfüllt** bezeichnet vollständigen Nachweis im aktuellen Phasenumfang. **Teilweise** benennt fertige Bestandteile eines größeren Zielzustands. **Vorbereitet** bezeichnet vorhandene Architektur oder Testinfrastruktur. **Offen** bezeichnet ausstehende fachliche Implementierung, auch wenn der Prototyp bereits eine Demo anbietet. [Technische Randbedingungen](../doc/target/02-constraints.md) · [FR-Testmatrix](requirements.md)

| Anforderung | Status Phase 0.7 | Phase für verbleibenden Umfang | Nachweis |
|---|---|---|---|
| C01 Rust, PostgreSQL, Bestandssystem | Erfüllt | 0.1–0.3 | Workspace-Build, DB-Integration, Browser und Compose |
| C02 REST und OpenAPI, vorhandene Endpunkte | Erfüllt | 0.1–0.6 | OpenAPI-Validator, Router-, DB- und Stack-Tests |
| C02 Eigene REST-API als ausschließlicher Datenweg, Bearer | Teilweise | S1–S8 | Same-Origin-Proxy und Katalog-API. Hauptansichten lesen noch Demo-Daten, Kartenkacheln und manueller Overpass-Abruf bleiben im Browser. |
| C03 Ports & Adapters und Backend-Regeln | Erfüllt für Foundation | Ab S1 fachlich ausbauen | Crate-Graph, Core-Unit, Adapter-Tests |
| C04 Compose, Dev-Container und Make-Grundziele | Erfüllt für lokales Linux/AMD64 | 0.3, 0.4, 0.7 | Clean-Checkout-, Compose-, Make- und Dev-Verifikation |
| C05 Secret-freie Ausgangskonfiguration | Teilweise | 0.7 und vor öffentlichem Betrieb | Aktueller Scan, Git-Historienbefund, Laufzeitvariablen und Ignore-Regeln |
| C06 Healthchecks, JSON-Logging, IDs, Metrics | Erfüllt für lokalen Betrieb | 0.5, 0.7 | Positiv- und Ausfallproben, Metrik-Deltas, Logkorrelation, Nginx-Probe |
| C06 Horizontale Skalierung | Teilweise | 0.7 Backend, spätere Verteilung für öffentliche Umgebung | Zwei Backend-Replikate. Frontend zustandslos. Ein einzelner veröffentlichter Standard-Frontend-Port im lokalen Compose-Entwurf. |
| C07 Coverage und Testpläne | Erfüllt für aktuellen Core | 0.6, fortlaufend | 80-%-Gate einschließlich Negativprobe, HTML/JSON und FR-Testmatrix |
| C07 Fachliche E2E über alle Schichten | Vorbereitet | S1–S8 | Playwright-Demo-Tests und Compose-Browser mit separatem Katalogabruf |
| C08 Kleine, gepinnte Run-Images, Rechte, Registry | Teilweise | 0.3, 0.7 und später Registry | Dockerfiles, Container-Inspektion, OS-Scans. Registry-Publikation folgt. |
| C09 Kubernetes, Team-Namespace, Continuous Delivery | Offen | Spätere Auslieferungsphase | Ziel-Verteilungssicht |
| C09 SemVer-Release je Slice, Changelog, E2E-Nachweis, Versionsanzeige | Offen | Spätere Auslieferungsphase | Zielvorgaben für `make release` |
| C09 Deployment und Minor-Updates | Offen | Spätere Auslieferungsphase | Zielvorgaben für `make deploy` und `make update` |

| FR | Status und aktueller Nachweis | Slice |
|---|---|---|
| FR-01 | Offen. Demo listet lokale Treffen. | S1 |
| FR-02 | Offen. `features` prüft Demo-Filter. Bei der Implementierung gehören Datum und „Heute“ zum selben Slice. | S1 |
| FR-03 | Offen. Browser prüft Demo-Treffendetails. | S1 |
| FR-04 / FR-05 | Offen. `smoke` prüft lokalen Beitritt, Rückzug und sichtbare Kapazität. | S1 |
| FR-06 | Offen. Warteliste und automatisches Nachrücken erfordern dauerhafte, atomare Regeln. | S3 |
| FR-07 | Offen. `smoke` prüft lokales Anlegen. Serverkatalog und Orts-IDs sind als Auswahlgrundlage vorhanden. | S1 |
| FR-08 | Offen. `features` prüft das Demo-Quorum. | S3 |
| FR-09 / FR-10 | Offen. `smoke` und `features` prüfen lokale Bearbeitung und Absage. | S3 |
| FR-11 | Offen. `features` prüft den Demo-Direktaufruf mit lokalem Zustand. | S4 |
| FR-12 | Offen. Demo-Download vorhanden, Semikolon-Escaping fehlerhaft. | S4 |
| FR-13 | Offen. Profil-Prototyp vorhanden, persistierte getrennte Listen fehlen. | S3 |
| FR-14 | Teilweise. Persistenter, verifizierter API-Katalog aus allen 25 Originalorten. Die Ortswahl eines serverseitig gespeicherten Treffens folgt in S1. | 0.2 und S1 |
| FR-15 / FR-16 | Teilweise. Kartenfilter, geprüfte Ortsdetails und Unbekannt-Angaben im Prototyp getestet. API-Anbindung und serverseitiger Bezug zu geplanten Treffen fehlen. | S2 |
| FR-17 | Vorbereitet. Herkunft im Katalog, lokale Aufbereitung und dokumentierter Live-Fehler. Serverseitiger periodischer Import offen. | S6 |
| FR-18 | Offen. Altersgrenze im Demo-Browser geprüft. Hochschul-Domänen, Passwort und Persistenz folgen in S1. | S1 |
| FR-19 | Offen. Demo-Anmeldung und Abmelden im Browser getestet. Bearer-Sessions folgen in S1. | S1 |
| FR-20 | Offen. Demo-Sichtbarkeit und Profiländerung teilweise getestet. Serverseitige Sichtbarkeitsregeln folgen. | S5 |
| FR-21 | Offen. Bestätigungslink und Nachweise fehlen. | S5 |
| FR-22 | Offen. Browser prüft die Demo-Gruppenmitgliedschaft. | S7 |
| FR-23 | Offen. Vorhandener lokaler Test meldet eine Gruppe. Treffenmeldungen folgen in S5. | S5 |
| FR-24 | Offen. Demo-Chat und Zugriff nach Teilnahme beziehungsweise Rückzug im Browser geprüft. | S8 |

## 9. Coverage

`make unit-tests` führt sieben Core-Bibliotheks-Unit-Tests für die Messung aus. Erreicht wurden **14 von 14 Zeilen, 15 von 15 Regionen und 5 von 5 Funktionen**, jeweils **100 %**. Das Gate verlangt 80 % ausführbare Zeilen des Core. Die Quote erfasst eine kleine Foundation und nur ihren Geschäftslogik-Code. In der separaten Negativprobe mit vier Domänentests blieben 7 Anwendungszeilen ungedeckt. Das Gate verweigerte 50 % mit Exit 1. [HTML-Bericht](../coverage/backend-unit/html/index.html) · [LLVM-JSON](../coverage/backend-unit/llvm-cov.json) · [Messbereich](README.md)

## 10. Tatsächlich durchgeführte Tests

| Prüfung | Ausführung und Ergebnis |
|---|---|
| `make check` | Rustfmt, Cargo-Check aller Workspace-Targets und Clippy mit `-D warnings` erfolgreich. |
| `make unit-tests` | Coverage-Gate erfolgreich. Regulär 26 Rust-Tests, dazu die sieben Core-Tests im getrennten Coverage-Lauf. Die Datenbank-Integration ist im regulären Rust-Aufruf bewusst markiert und läuft über ihr eigenes Ziel. 30 Geodaten-, 23 Ortsinfo- und 6 Python-Prüfungen plus JavaScript-Syntax. |
| `make integration-tests` | PostgreSQL-Integration erfolgreich. Atomarer Seed bei einer ungültigen Zeile, parallele Initialisierung mit Ergebnis 25 plus 0, erneute Initialisierung, Wiederbefüllung einer fehlenden Zeile, feldweiser Katalogvergleich und DB-Fehlerantworten geprüft. |
| `make e2e-tests` | Vier lokale Browser-Suites mit 18, 120, 60 und 69 Prüfungen. Dazu Compose-Browser mit 25 Ortskarten, Details, synthetischem Laufzeitschlüssel und REST-Abruf. Die Betriebsprobe verifiziert Log- und Metrikfelder, öffentlichen Ausschluss interner Pfade, DB-Ausfall, Wiederherstellung und separat einen Nginx-Proxyfehler. |
| Abschließendes `make test` | Exit 0 auf dem Host nach der letzten Image-Korrektur. Alle lokalen Pflichtprüfungen einschließlich der Browser- und Compose-Betriebsprüfung liefen durch. |
| Zusätzliche Make-Ziele | `help`, `format`, `build`, `start`, `stop` und `logs` ausgeführt. `logs` wurde nach empfangenen Ereignissen zeitbegrenzt beendet. `coverage` und alle internen Testziele wurden durch die Sammelziele ausgeführt. |
| OpenAPI | `openapi-spec-validator 0.9.0` validiert OpenAPI 3.1.2. Die Router- und Integrationsprüfungen decken die dokumentierten positiven und Fehlerantworten ab. Die Live-Probe validiert GET-Antworten mit JSON Schema inklusive `Place`-Unterobjekten und prüft HEAD ohne Body sowie Request-ID und Medienformate. Der Metrik-Exporter-Fehler `500` wurde im Code geprüft. Bei den Laufzeitproben exportierte er erfolgreich. |
| Zwei parallele Instanzen | Auf leerem Projekt je ein Start gegen dieselbe DB mit zusammen 25 Inserts und einer erfolgreichen Migration. Bei einer Serie von 32 Proxy-Anfragen wurden je 16 Request-IDs in den zwei Backend-Logs gefunden. Nach Stopp einer Instanz blieben Kataloganfragen über die andere verfügbar. Nach Wiedereinstieg wurden beide Instanzen wieder adressiert. |
| Persistenz und harter DB-Stopp | Der isolierte Prüfstack behielt eine temporäre Katalogänderung nach Stoppen der DB und anschließendem Neuaufbau aller Container. Die PostgreSQL-Systemidentität und das Named Volume blieben gleich. Während des DB-Stopps lieferten beide Backends Liveness `200` und Readiness `503`. Der öffentliche Katalog lieferte `503`. Der Wiederanlauf benötigte keinen Backend-Neustart. Die Teständerung wurde zurückgesetzt und der vollständige Katalog erneut verglichen. Anschließend wurde das finale PostgreSQL-Image mit dem neuen Starthelfer am selben Abnahme-Volume gestartet. Cluster-ID und die 25 Katalogzeilen blieben erhalten. |
| Prozessrechte und Erreichbarkeit | `nginx -t`, Port- und Netzwerk-Inspektion, UID-Prüfung und HTTP-Proben erfolgreich. Lediglich der Frontend-Port ist auf Host-Loopback gebunden. GET auf `/health`, `/ready` und `/metrics` über den öffentlichen Nginx-Port sowie Prüfpfade für Test-, Git-, Konfigurations- und Backend-Dateien blieben öffentlich unerreichbar. |
| Sicherheitswerkzeuge | Aktueller Gitleaks-Scan ohne Treffer, Historienbefund gesondert behandelt. npm- und RustSec-Scans, Trivy OS/Go sowie Herstellerstand durchgeführt. Nachprüfung der drei Laufzeit-Images ohne Treffer im untersuchten Umfang. |
| Bekannte Fehler und negative Kontrollen | Coverage-Negativprobe meldete erwartete 50 % und Exit 1. Der separate iCalendar-Vergleich reproduzierte das fehlerhafte Semikolon-Escaping mit Exit 1. Beim ersten Stack-Prüfversuch kam die Hilfsprobe wegen Netcat-EOF zu früh zurück. Der korrigierte HTTP-Prüfweg lieferte die oben aufgeführten Resultate. Eine Zwischenfassung des PostgreSQL-Image-Builds scheiterte am fehlenden Symlink-Zielverzeichnis. Der finale Build erzeugt es explizit. |
| Optionale Live-Dienste | `npm --prefix StadtConnect run test:live` separat ausgeführt, Exit 1. Overpass lieferte das bekannte falsche Format. CARTO-Prüfungen mit Schlüssel waren mangels freigegebenem Schlüssel nicht ausführbar. Eine anonyme PNG-Probe war erreichbar. |

## 11. Reproduzierbare Entwicklungsumgebung

Für die lokale Abnahme wurde eine Arbeitskopie frisch aus `e67ba25` geklont. `npm --prefix StadtConnect ci` installierte aus der Lockdatei. Die Korrekturen wurden anschließend als Arbeitsbaumdateien übertragen. Der Stack wurde aus dem Checkout gebaut und gestartet. Der Hostlauf verwendete die dokumentierte Laufzeitkonfiguration mit einem pro Testprojekt zur Laufzeit erzeugten Passwort und dynamischem Loopback-Port. Die private `.env`-Datei wurde für die Abnahme durch die funktional gleichwertige Prozessumgebung ersetzt. Der Host verwendete das vorhandene Chromium 139.0.7258.154. Der Dev-Container verwendete das zu Playwright gehörende Chromium 159.0.8154.6.

Die Dev-Definition wurde mit Compose gebaut und ausgeführt. Docker Hub antwortete beim Abruf neuer Docker-Komponenten vorübergehend mit HTTP 429. Die Docker-CLI- und DinD-Images wurden über den dokumentierten Mirror geladen. Beide Mirror-Manifeste stimmten mit den gepinnten Docker-Hub-Digests überein. Verifiziert wurden UID 1000, GID 29999 für den eigenen Unix-Socket, Docker 29.10.1 für Client und Server, Compose v5.8.0, Buildx 0.39.1, Storage-Treiber `overlay2` in `/var/lib/docker` und die Abwesenheit eines Docker-TCP-Listeners. Die Compose-Integration startete PostgreSQL im eigenen Docker-Dienst. Der vollständige Pflichtlauf im Dev-Container einschließlich Playwright und der Compose-Betriebsprüfung war erfolgreich. Die PostgreSQL-Integration wurde im Dev-Container nach der letzten Image-Korrektur erfolgreich wiederholt. Der vollständige Pflichtlauf des finalen Image-Stands war anschließend auf dem Host erfolgreich.

Die Rust- und npm-Auflösung, Basisimage-Digests und der Debian-Snapshot sind festgelegt. Alpine-Patches stammen zur Build-Zeit aus den stabilen Distributionszweigen und können sich zwischen Neubauten ändern. Geprüft wurde die funktionale Reproduzierbarkeit auf Linux/AMD64. Ein bitidentischer Neubau zu späteren Zeitpunkten und die Ausführung des Editor-Dialogs sowie anderer Hostplattformen wurden nicht geprüft.

## 12. Einschränkungen und offene Aufgaben

- Optionale Live-Dienste. Overpass lieferte HTTP 200, `text/html` und null Elemente. Der Browser-Live-Test und die authentifizierte CARTO-Kachelprüfung konnten ohne freigegebenen Browser-Schlüssel nicht ausgeführt werden. Eine anonyme Einzelprobe ergab `200 image/png`. Das prüft nur den Transport und erlaubt keine Aussage über Wasserzeichen oder freigegebene Nutzung.
- Der Betreiber kann den historischen CARTO-Schlüssel über den Anbieter sperren oder rotieren und Umfang und Restriktionen im Konto prüfen. Git-Historienänderungen erfordern eine eigene Abstimmung. Bei S2 muss der Kachel-Anbieter den geplanten Backend-Zugriff gestatten. CARTO knüpft Proxy- und Weiterverteilung an seine Bedingungen. [CARTO-Bedingungen](https://carto.com/legal/basemap-terms/)
- Der laufende Host-Docker-Dienst und der Host-Kernel gehören zur lokalen Vertrauensgrenze. ARM64, macOS, Windows/WSL und die Editor-Oberfläche wurden in dieser Umgebung nicht ausgeführt. Produktions-TLS, Rollen, Registry, Kubernetes, Releases und Deployment bleiben in der Zielplanung.
- Für S1 ist ein betrieblich sicherer Weg für personenbezogene Daten zu entscheiden. Dazu gehören die DB-Rollen, der lokale Pilotumfang und das Verbot einer öffentlichen Teilnahme vor E-Mail-Bestätigung gemäß Slice-Plan. Automatische Verfügbarkeits- und Ressourcenalarme gehören in die spätere Betriebsumgebung.

## 13. Git-Status

`git status --short --branch` meldet `feat/backend-foundation` bei `e67ba25` mit Arbeitsbaumänderungen aus diesem Bericht. 26 versionierte Dateien sind geändert, fünf Dateien sind neu. Der Index ist leer. `git diff --check` ist erfolgreich. Die Commit-Historie und die Remote-Refs blieben unverändert. `core.autocrlf=false` und die versionierte `.gitattributes` liefern LF für Text und CRLF für Windows-Skripte im frischen Checkout. `origin` enthält keine HTTP-Benutzerdaten im konfigurierten Remote-URL. Browserausgaben, Cargo-Builds und Coverage bleiben ignoriert. Testprojekte wurden unter eigenen Namen betrieben. Bestehende Docker-Volumes wurden belassen. Die neu erzeugten Abnahme- und Dev-Volumes wurden ebenfalls belassen.

## 14. Abschlussentscheidung

Phase 0 kann für den lokalen Einstieg in S1 abgeschlossen werden. Der Katalog, der öffentliche Lesevertrag, der getrennte Betriebszugriff und die Datenbank-Wiederherstellung sind im laufenden Stack bestätigt. Der aktuelle Stack lädt ausschließlich einen eigens konfigurierten Browser-Schlüssel. Dessen historischen Vorgänger kann nur der Anbieter-Kontoinhaber sperren oder rotieren. Die verbleibenden Befunde zu Entwicklungswerkzeugen und die offenen Produktionsvoraussetzungen werden vor einer Ausweitung des Betriebs erneut bewertet.

## 15. Konkreter Implementierungsplan für S1

Die folgenden Vorschläge dokumentieren den Abnahmestand der Foundation. Für die Weiterarbeit gelten die [S1.1-Grundlagen](../doc/target/s1/README.md), der [Paketplan](../plan/s1.md) und die [aktuelle Teststrategie](README.md#pruefstrategie-je-aenderung).

| Arbeitspaket | Umsetzung und Abnahmekriterium |
|---|---|
| 1. Vertrag und Module | Core-Module für Konten und Treffen mit schmalen ein- und ausgehenden Ports, fester Testuhr und typisierten Fehlern. OpenAPI pro Arbeitspaket mit öffentlichen GETs und Bearer für geschützte Schreibpfade ergänzen. Für neue Fehler `application/problem+json` mit festen Codes, Feldfehlern und Request-ID verwenden. Bestehende Katalogoperation bleibt kompatibel. |
| 2. Registrierung und Konten | Neue SQLx-Migration für `users` mit UUID, Anzeigename, normalisierter eindeutiger E-Mail, `birth_date DATE`, PHC-Passwort-Hash und Erstellzeit. Exact-Match-Freigabeliste der fachlich bestätigten Hochschul-Domänen. Subdomains nur per explizitem Eintrag. Datum syntaktisch und fachlich validieren und Volljährigkeit mit der Testuhr nach Kalenderdatum prüfen. Gleichzeitige Registrierung durch DB-Unique-Constraint absichern. S5 kann Bestätigungsstatus per eigener Migration ergänzen. |
| 3. Anmeldung und Widerruf | Kryptoadapter mit Argon2id, individuellem Zufallssalt und PHC-Parametern. Mit mindestens 19 MiB, 2 Iterationen, Parallelität 1 beginnen und auf Zielhardware messen. CPU-/speicherintensive Arbeit über begrenzte parallele Ausführung vom Tokio-Requestpfad entkoppeln. Anmeldung mit einheitlichem Fehler für unbekannte Adresse und falsches Passwort, Rate-Limits und begrenzten Eingaben. `sessions` mit SHA-256-Digest eines CSPRNG-Tokens aus 32 Byte, Konto-FK, Ablaufdatum und Erstellzeit. Base64url-Token nur bei Login zurückgeben, Sessions per Logout löschen und Ablauf bei jeder Nutzung prüfen. Browser hält das Token im Arbeitsspeicher. [OWASP Password Storage](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html) |
| 4. Treffenmodell und Gastansicht | Migration für `meetups` mit UUID, Host-FK, Orts-FK auf den vorhandenen Katalog, Art, Kategorie, Titel, `starts_at timestamptz`, Treffpunkt, Kapazität und Niveau oder Lernthema. Listendetail mit Anzeigename und freien Plätzen. Parametergebundene Filter auf Kategorie, Bezirk und Datum. Der Core bildet „Heute“ mit der festen Uhr auf `[Mitternacht, nächste Mitternacht)` in `Europe/Berlin` ab. UTC-Zeiten über REST. Ordnen nach Start und stabiler ID. Lage-, Zeit-, Pflichtfeld- und Kapazitätsgrenzen im Core. |
| 5. Geschützte Aktionen | Axum-Extractor prüft das Session-Token. Die Anwendung entscheidet anhand der authentifizierten Konto-ID. Host-ID aus der Session beziehen und öffentliche DTOs auf freigegebene Felder begrenzen. Konto-E-Mail, Geburtsdatum, Passwort-Hash und Token-Hash bleiben auf private Vorgänge begrenzt. Vorgesehene Operationen `POST /api/meetups`, `POST /api/meetups/{id}/participants` und `DELETE /api/meetups/{id}/participants/me` nach Zielvertrag. `POST /api/auth/register`, `/login` und `/logout` bilden den Konto- und Sessionablauf. |
| 6. Kapazität und Teilnahme | `participations` mit zusammengesetztem Primärschlüssel `(meetup_id, user_id)`, beiden Fremdschlüsseln und Beitrittszeit. In jeder kapazitätsrelevanten Mutation dieselbe Treffenszeile `FOR UPDATE` sperren. Danach Existenz, Zeit und Berechtigung prüfen, Doppelbeitritt erkennen und bestätigte Teilnahmen im selben Commit gegen die Kapazität prüfen. Bei `READ COMMITTED` erfolgt die Zählung in einem Statement nach Sperrerwerb. Der zweite parallele Beitritt auf den letzten Platz erhält einen definierten Konflikt. Rückzug und etwaige Host-Teilnahme folgen derselben Konsistenzregel. [PostgreSQL-Sperren](https://www.postgresql.org/docs/17/explicit-locking.html) |
| 7. Frontend anbinden | Kleinen Same-Origin-API-Client an bestehenden Oberflächen verwenden. Live-Katalog für die Ortswahl, API-Liste und Detailansicht, Anlegen und Teilnahme anbinden. Vorhandene Controls für Kategorie, Bezirk, Datum und „Heute“ verbinden. CSP, sichere Ausgabe in DOM-Templates und Schutz der API-Antworten vor browserseitigem Caching für die neuen personenbezogenen Inhalte prüfen. Leer-, Lade-, Fehler- und Autorisierungszustände darstellen. Registrierungs- und Login-Eingaben, private Sitzungsdaten und Demo-Zustand getrennt halten. Keine Demo-Treffen oder Demo-Konten importieren. |
| 8. Tests und Review | Core-Unit für Altersstichtag, erlaubte Domains, Zeitwechsel, fachliche Kapazität und Berechtigungen. PostgreSQL-Integration für Migration, Dubletten, Hash, Widerruf, Ablauf und parallele letzte Plätze aus separaten Verbindungen bzw. Instanzen mit einer Startbarriere. API-Vertrag für öffentliche GETs, Filter, `400/401/403/404/409/503`, Fehlerformat und fehlende PII. E2E über Gast und zwei getrennte Browser-Kontexte für Anmeldung, reales Treffen, „Heute“, Teilnahme, Rückzug und erneute Platzvergabe. Vollständiges `make test` und 80-%-Gate pro Paket. |

## 16. Fachliche Entscheidungen vor S1

1. **Zulässige Hochschulen und Domainliste.** Welche Institutionen und konkret welche studentischen Domains beziehungsweise Subdomains sind zugelassen? Werden Beschäftigten- oder Alumni-Adressen ausgeschlossen? Wie werden Alias- und Groß-/Kleinschreibungsregeln bei der Kontoeindeutigkeit behandelt?
2. **Altersstichtag.** Europe/Berlin als Bezugstag bestätigen. Für den 29. Februar in einem Nichtschaltjahr festlegen, ab welchem Tag die Altersgrenze erreicht ist. Festlegen, wer gespeicherte Geburtsdaten sehen darf und welche Löschfristen gelten.
3. **Pilot und E-Mail-Bestätigung.** Erlaubte Nutzergruppe vor S5 bestätigen. Der Slice-Plan sieht E-Mail-Bestätigung vor öffentlichem Einsatz vor. Klären, ob der geschlossene Pilot weitere Zugangsbeschränkungen braucht.
4. **Passwort und Session.** Mindest-/Maximallänge, maximale Anmeldeversuche, Laufzeit und Anzahl paralleler Sessions bestätigen. Logout der aktuellen Session oder Logout aller Geräte als gewünschtes Verhalten festlegen. Ablauf und erneutes Anmelden nach Reload verständlich im UI beschreiben.
5. **Treffenzeit und Filter.** Sichtbarkeit bereits begonnener Treffen und Endzeit im MVP klären. Vorschlag für kombinierte Datumseingaben: `today=true` und ein explizites abweichendes Datum führen zu einem Feldfehler. Lücken und mehrdeutige lokale Uhrzeiten bei der Zeitumstellung definieren.
6. **Kapazität, Host und Teilnahme.** Zählt der Host als erster bestätigter Platz wie in der Demo? Darf er die eigene Teilnahme zurückziehen? Kapazitätsgrenzen und Teilnahme-/Rückzugsfrist festlegen. Festlegen, welche Antwort wiederholte Beitritte und Rückzüge erhalten.
7. **Öffentliche Treffendetails.** Welcher Anzeigename und welche Angaben zu Niveau, Lernthema und Treffpunkt sind Pflicht und öffentlich? Kategorien und Zuordnung zwischen Treffentyp, Sportart und Ortskategorie finalisieren.
