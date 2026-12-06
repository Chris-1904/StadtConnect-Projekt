# Arbeitsanweisungen für Codex in StadtConnect Mannheim

## Auftrag und Quellen

- Lies vor der Umsetzung die betroffenen [fachlichen Anforderungen](requirements/functional-requirements.md), die [Ist-Architektur](doc/current/README.md), den [OpenAPI-Vertrag](doc/current/openapi.yaml), die [Zielarchitektur](doc/target/README.md) und die [Vertical-Slice-Planung](plan/slices.md). Berücksichtige die jeweilige Entwicklungsphase und den beauftragten Slice.
- Verwende vorhandene Implementierungen und Befehle. Erhalte das bestehende Design, sofern keine Designänderung beauftragt wurde.

## Architektur und Produktivdaten

- Berücksichtige für S1 die [beschlossenen Geschäftsregeln](doc/target/s1/README.md), die [Architekturentscheidungen](doc/target/09-architecture-decisions.md) sowie die Entwürfe zu [REST](doc/target/s1/api.md), [Sicherheit](doc/target/s1/security.md) und [Persistenz](doc/target/s1/persistence.md). Ergänze den Ist-Vertrag erst für umgesetzte Operationen. Vor S5 gilt geschlossener Entwicklungs- und Testbetrieb mit synthetischen Konten.

- Verwende Rust, Axum, PostgreSQL, SQLx und Ports & Adapters. Lege Geschäftslogik bevorzugt im Backend ab. Halte den Core unabhängig von HTTP-Framework und Datenbank. Axum und SQLx gehören in die Adapter. Der Server verdrahtet die Bausteine.
- Leite Frontend-Anfragen nach abgeschlossener Migration ausschließlich über das eigene Backend. Implementierte REST-Endpunkte müssen mit der OpenAPI-Spezifikation übereinstimmen. Aktualisiere Spezifikation und passende Tests gemeinsam, wenn der Auftrag den Vertrag ändert.
- Verwende ausschließlich die 25 realen Orte aus `StadtConnect/data/catalog.json` als initiale Produktivdaten. Halte Demo-Konten und Demo-Aktivitäten aus der Produktivdatenbank.
- Erlaube die Registrierung ausschließlich mit zugelassenen Hochschul-E-Mail-Adressen. Berücksichtige dabei FR-18 und FR-21, sobald Registrierung beziehungsweise E-Mail-Verifizierung beauftragt werden.
- Halte Secrets aus dem Repository und aus Logs. Verwende lokale, ignorierte Konfigurationsdateien oder Laufzeitvariablen für Zugangsdaten.

## Tests und Review

- Teste jede Änderung gemäß [Prüfstrategie je Änderung](testing/README.md#pruefstrategie-je-aenderung). Verwende `make check` und die passenden Ziele aus [der README](README.md#make-befehle). Führe für Änderungen über mehrere Schichten die davon betroffenen Prüfungen bis zum Browser aus. Schwäche Tests nie ab, um Fehler zu verdecken. Dokumentiere Fehlschläge und ausgefallene Prüfungen.
- Die Backend-Geschäftslogik braucht mindestens 80 Prozent Zeilenabdeckung aus Core-Unit-Tests. `make unit-tests` führt das Coverage-Gate aus. HTML- und JSON-Berichte liegen unter `coverage/backend-unit/`. Unit-Testcode gehört für diese Messung in getrennte `tests.rs`-Dateien. Generierte Berichte und Build-Artefakte bleiben außerhalb von Git. [Messbereich und Prüfungen](testing/README.md)
- Pflege bei funktionalen Änderungen den Bezug zu FR-IDs und zum jeweiligen Slice in der [Testmatrix](testing/requirements.md). Führe nach jedem abgeschlossenen Vertical Slice den vollständigen lokalen Testlauf mit `make test` aus. Externe Live-Tests und bekannte Defekte sind separat dokumentiert.
- Verwende die [Code-Review-Checkliste](testing/review-checklist.md) für Umfang, Architektur, OpenAPI, Sicherheit, Datenschutz, Fehlerbehandlung, Migrationen, Produktivdaten, Testnachweise, Dokumentation und Git-Diff.

## Zusammenarbeit

- Führe Commits, Pushes und Merges ausschließlich nach ausdrücklichem Auftrag aus.
- Erstelle nach jeder größeren Aufgabe einen Abschlussbericht auf Deutsch mit Änderungen, Prüfergebnissen, offenen Punkten und Abweichungen.

## Efficient resource and context usage

- Read only files relevant to the current task.
- Avoid repeatedly reading unchanged documentation and source files.
- Reuse existing implementations, test results and architectural decisions.
- Limit terminal output to relevant results and errors.
- Store verbose build and test logs locally and inspect only relevant sections.
- Avoid redundant analysis, builds and test executions.
- Run targeted tests during individual implementation tasks.
- Run the complete test suite at the end of each Vertical Slice and when changes have broad architectural or security implications.
- Reuse Docker build caches and existing dependencies whenever appropriate.
- Avoid unnecessary refactoring and changes outside the assigned scope.
- Keep progress messages concise.
- Keep German completion reports focused on:
  1. Implemented functionality
  2. Changed files
  3. Security considerations
  4. Test results and coverage
  5. Known issues, deviations and omitted tests
  6. Git status
- Save completion reports outside the repository in `/media/sf_StadtConnect-Berichte/`, using `~/Desktop/StadtConnect-Berichte/` as fallback.
- Output only a short completion summary and the report path in the chat.
- Never compromise security, code quality, architectural requirements or required test coverage to reduce resource consumption.
