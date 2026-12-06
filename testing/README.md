# Testpläne und Qualitätssicherung

Die [Testmatrix](requirements.md) ordnet die Prüfungen den Anforderungen FR-01 bis FR-24 zu. Die [Review-Checkliste](review-checklist.md) gilt für Änderungen am Projekt. Reproduzierbare Defekte und externe Dienstprobleme stehen unter [Bekannte Fehler](known-issues.md).

## Lokale Pflichtprüfungen

| Ebene | Aufruf | Gegenstand und Testdaten |
|---|---|---|
| Statische Prüfung | `make check` | Rust-Formatierung, Cargo-Check aller Targets und Clippy mit Warnungen als Fehler. |
| Unit, Backend-Logik | `make coverage` innerhalb von `make unit-tests` | Bibliotheks-Unit-Tests von `stadtconnect-core`. Der Katalog-Anwendungsfall verwendet einen Repository-Ersatz, die Regel zur Erstbefüllung verwendet synthetische Orts-IDs. Kontoregeln und Registrierung verwenden eine feste Uhr und Port-Fakes. |
| Unit und Prozessintegration, Backend | `make unit-tests` | Regulärer Cargo-Workspace-Lauf. Zusätzlich zum Core prüft er Adaptercode, Konfiguration und den Start des Server-Binaries in Subprozessen. Der Test mit echter PostgreSQL-Instanz läuft im Integrationsziel. |
| Unit und lokale Datenprüfung, Frontend | `make unit-tests` | JavaScript-Syntax, Geometrie, Ortsinformationen und Python-Extraktion anhand lokaler Dateien. |
| API-Vertrag im Prozess | `make unit-tests` | Axum-Router mit Ersatz für Anwendungsport und DB-Readiness. Prüft Methoden, Statuscodes, Antworten, Request-IDs und Metriken. Antworten werden in den Vertragstests gezielt mit [OpenAPI](../doc/current/openapi.yaml) abgeglichen. |
| Integration mit PostgreSQL | `make integration-tests` | Isolierte PostgreSQL-Instanz im Arbeitsspeicher. Prüft Migrationen, parallele und erneute Initialisierung, die Katalogdaten, Readiness, Rollen, Registrierung, Sitzungen und gemeinsame Quoten mit separaten Datenbankverbindungen. |
| Treffensschema und Treffensvertrag | `make meetup-tests` | Isoliertes Upgrade von S1.3 und S1.4, Constraints und Rechte, Gastabfragen, atomare Host-Teilnahme, Änderungen eigener Teilnahmen und HTTP über Nginx und zwei Backend-Replikate. |
| Lokaler Browser | `make browser-tests` | Playwright prüft die Oberfläche gegen simulierte Same-Origin-REST-Antworten. Abgedeckt sind Ortsdetails, Mobilansichten, Cursor, Kalenderumstellung und Sitzungsfehler. |
| S1-Oberfläche im Stack | `make frontend-e2e-tests` | Chromium (en-US) und Firefox (de-DE) prüfen die S1-Oberfläche über Nginx, Rust und isoliertes PostgreSQL mit synthetischen Konten. `make frontend-regression-tests` führt dieselben Browserfälle gezielt aus und lässt die Release-Proben für Neuinstallation und Backup-Wiederherstellung aus. |
| End-to-End und Betrieb | `make e2e-tests` | Playwright lädt das Frontend über Nginx und ruft getrennt den Ortskatalog über dieselbe Origin ab. Ein Stack-Test prüft zusätzlich Metriken, Request-ID-Korrelation, Datenschutz und Wiederherstellung nach einer pausierten Datenbank. Der Registrierungs-Smoke nutzt Nginx und zwei echte Backend-Prozesse. Synthetische Konten werden ausschließlich in der flüchtigen Testdatenbank angelegt. |
| Authentifizierung im Browser und Stack | `make auth-e2e-tests` | Isolierter Stack mit Nginx, PostgreSQL und zwei Backend-Prozessen, gezielt adressierte parallele Aufrufe, Quoten, Neustart, Logout-Konkurrenz und Chromium über Loopback-HTTP sowie TLS mit temporärem Zertifikat. |


`make test` startet alle Pflichtprüfungen mit GNU Make im Keep-going-Modus. Unabhängige Ziele laufen nach einem Fehler weiter. Jeder fehlgeschlagene Pflichtschritt führt zu einem von null verschiedenen Exit-Code. Laufprotokolle der Frontend-Tests liegen in `StadtConnect/tests/artifacts/`. Die Docker-Tests verwenden pro Lauf ein eigenes Compose-Projekt und dynamische Loopback-Ports. Sie entfernen ihre Container und Netzwerke und behalten vorhandene Docker-Volumes.

<a name="pruefstrategie-je-aenderung"></a>

## Prüfstrategie je Änderung

| Anlass | Pflichtumfang |
|---|---|
| Einzelnes Arbeitspaket | `make check` und gezielte Prüfungen der betroffenen Module, Grenzwerte und Fehlerpfade. Bei Core-Änderungen das 80-Prozent-Gate per `make unit-tests`. Bei API-, DB- und UI-Änderungen die betroffenen Vertrags-, PostgreSQL- und Browser-Prüfungen ausführen. Änderungen über mehrere Schichten bis zum Browser prüfen. |
| Sicherheitskritische Änderung | Zusätzlich umfassende positive und negative Tests der betroffenen Sicherheitskette einschließlich Core/Coverage, API, realer DB, Browser und Proxy soweit beteiligt. Beispiele sind Domain/Alter, Passwörter, Rollen, Bearer, Reload, Logout, CSRF, Rate-Limits, Datenschutz und konkurrierende Rechte-/Kapazitätsänderungen. Bei Verteilung und Konkurrenz mit mindestens zwei Backend-Instanzen oder getrennten DB-Verbindungen entsprechend dem Prüffall testen. |
| Abgeschlossener Vertical Slice | Vollständiges `make test` mit Statistik und Fehlerstatus, OpenAPI-Validierung bei Vertragsänderungen, Review und FR-bezogene Abnahme. Release-Nachweise sind dem Quellstand zuzuordnen. |
| Dokumentations- oder Vertragsentwurf | `make check`, interne Links, Übereinstimmung mit FR, Ist- und Zielarchitektur und gegebenenfalls OpenAPI-Validierung. Ausgeführte Foundation-Tests und geplante Fachtests im Bericht eindeutig benennen. |

Die [S1-Abnahmefälle](s1-acceptance.md) konkretisieren die positive und negative Abdeckung je FR. Dokumentiere Befehl, Ergebnis, relevanten Fehler und gegebenenfalls ausgefallene Prüfungen. Externe Live-Tests und bekannte Defekte bleiben separat dokumentiert. Beide OpenAPI-Dokumente lassen sich mit `openapi-spec-validator` 0.9.0 aus einer temporären Python-Umgebung prüfen.

```sh
openapi-spec-validator doc/current/openapi.yaml doc/target/s1/openapi.yaml
```

## Coverage der Backend-Geschäftslogik

`cargo-llvm-cov` 0.9.3 verwendet LLVM Source-Based Coverage aus der Rust-Komponente `llvm-tools-preview`. Gemessen werden die ausführbaren Quellzeilen des gesamten produktiven Crates `stadtconnect-core` unter `src/backend/core/src/`:

- `core::domain` enthält Katalog-, Konto-, Sitzungs-, Treffens- und Teilnahmeregeln.
- `core::application` enthält die Anwendungsfälle für Katalog, Registrierung, Sitzungen, Treffen und Teilnahme.
- `core::ports` definiert die Ein- und Ausgabeports und fachlichen Lesefehler. Deklarationen ohne ausführbare Zeilen tragen keine Zeilen zur Quote bei. Das gilt auch für das Crate-Wurzelmodul und reine Datendeklarationen.

Der PostgreSQL-Adapter interpretiert die JSON-Schemaversion und persistiert den validierten Katalog. Sein technischer Code, SQL-Constraints, HTTP-Mapping, Middleware und Serverstart werden in den jeweiligen Prüfungen abgedeckt. Tests für diese Schichten laufen außerhalb der Coverage-Messung, ebenso Browser und E2E. Es gibt keine projektspezifische Ausschlussliste. Unit-Testcode liegt in `tests.rs`, die cargo-llvm-cov standardmäßig aus der Auswertung nimmt. Neue produktive Core-Module fallen automatisch in den Messbereich. Neue Fachregeln gehören in den Core.

Die Grenze beträgt mindestens **80 % Zeilenabdeckung** über alle messbaren Core-Zeilen. Die Berechnung verwendet die Summe der abgedeckten Zeilen geteilt durch die Summe der messbaren Zeilen. Der Tool-Aufruf prüft diese Quote ohne Rundung auf die im Bericht angezeigten Dezimalstellen. Auch eine leere Messung unterschreitet die Grenze. Regionen und Funktionen stehen ergänzend im Bericht. Die kleine Codebasis begrenzt die Aussagekraft der Quote. Testfälle müssen auch Fachregeln, Grenzwerte und Fehlerpfade belegen.

| Bericht | Pfad |
|---|---|
| HTML mit Quellzeilen und Dateiansichten | `coverage/backend-unit/html/index.html` |
| Maschinenlesbarer LLVM-JSON-Export mit Dateisummen und Segmenten | `coverage/backend-unit/llvm-cov.json` |
| Zeilenübersicht und Mindestprüfung | Ausgabe von `make coverage` |

Jeder Lauf erhebt neue Profile im separaten Core-Unit-Build-Verzeichnis `src/backend/target/llvm-cov-core-unit/`. Im Dev-Container liegt dieses Verzeichnis unter `CARGO_TARGET_DIR` außerhalb des Repositorys. Beide Berichte werden vor der Mindestprüfung erzeugt und sind bei Unterschreitung auswertbar. Werte einer fehlgeschlagenen oder abgebrochenen Messung sind nur zusammen mit dem Laufstatus zu verwenden.

### Negativprobe für die Mindestgrenze

Der folgende Diagnosebefehl misst absichtlich nur die Domänen-Tests. Der Core bleibt vollständig instrumentiert, die Anwendungsfälle bleiben in diesem Lauf unausgeführt. Die Auswahl lässt den Anwendungsfall aus und der Befehl endet mit Status 1. Das Diagnoseprofil bleibt vom Pflichtlauf getrennt.

```sh
CARGO_LLVM_COV_TARGET_DIR="$PWD/src/backend/target/llvm-cov-gate-check" \
  cargo llvm-cov --manifest-path src/backend/Cargo.toml --locked -p stadtconnect-core \
  --lib --no-cfg-coverage --fail-under-lines 80 --show-missing-lines -- domain::tests
```

Die Fehlerweitergabe des gesamten Pflichtlaufs lässt sich auf dem Host mit `STADTCONNECT_PYTHON=/bin/false make test` prüfen. Der Python-Schritt scheitert absichtlich. Die unabhängigen Ziele laufen weiter, und GNU Make beendet den Gesamtaufruf mit Status 2.

## Optionale externe Prüfungen

`npm --prefix StadtConnect run test:live` prüft echte CARTO-Kacheln im Browser und die Antworten von CARTO und Overpass. Die CARTO-Prüfungen benötigen `STADTCONNECT_CARTO_BROWSER_KEY` im Prozessumfeld. Die Overpass-Probe läuft auch ohne Karten-Schlüssel. Verfügbarkeit, Antwortformate und Limits externer Dienste schwanken. Die lokalen Pflichtprüfungen simulieren Dienste und führen keine Live-Abfragen gegen CARTO oder Overpass aus. Abhängigkeiten und Container-Images können beim ersten Aufbau einen Netzzugriff erfordern.

## Argon2id-Laufzeit

Die Referenzmessung wärmt einen Hash auf. Danach werden 20 einzelne Aufrufe und zehn Paare mit zwei gleichzeitig beauftragten Hashes im Release-Build gemessen. Die Messzeit umfasst den Aufruf des Blocking-Pfads. Minimum, Median, 95. Perzentil und Maximum werden in Millisekunden ausgegeben.

```sh
cargo test --locked --manifest-path src/backend/Cargo.toml -p stadtconnect-adapters \
  --release argon2id_release_benchmark -- --ignored --nocapture
```

## Release-Nachweise

`make release` führt `make test` mit den für das Release gebauten Images aus. Das Manifest ordnet das gemeinsame Testprotokoll einschließlich Browser- und Compose-Nachweisen dem Quellstand und den Image-IDs zu. Die S1-Frontend-Suite prüft zusätzlich die Produktversion im Footer, unveröffentlichte Backend-/DB-Ports, die Bestandsfreiheit einer Neuinstallation und die Wiederherstellung einer Sicherung in eine separate flüchtige Datenbank.
