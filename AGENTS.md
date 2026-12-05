# Arbeitsanweisungen für Codex in StadtConnect Mannheim

## Auftrag und Quellen

- Lies vor der Umsetzung die betroffenen [fachlichen Anforderungen](requirements/functional-requirements.md), die [Ist-Architektur](doc/current/README.md), den [OpenAPI-Vertrag](doc/current/openapi.yaml), die [Zielarchitektur](doc/target/README.md) und die [Vertical-Slice-Planung](plan/slices.md). Berücksichtige die jeweilige Entwicklungsphase und den beauftragten Slice.
- Verwende vorhandene Implementierungen und Befehle. Erhalte das bestehende Design, sofern keine Designänderung beauftragt wurde.

## Architektur und Produktivdaten

- Verwende Rust, Axum, PostgreSQL, SQLx und Ports & Adapters. Lege Geschäftslogik bevorzugt im Backend ab. Halte den Core unabhängig von HTTP-Framework und Datenbank. Axum und SQLx gehören in die Adapter. Der Server verdrahtet die Bausteine.
- Leite Frontend-Anfragen nach abgeschlossener Migration ausschließlich über das eigene Backend. Implementierte REST-Endpunkte müssen mit der OpenAPI-Spezifikation übereinstimmen. Aktualisiere Spezifikation und passende Tests gemeinsam, wenn der Auftrag den Vertrag ändert.
- Verwende ausschließlich die 25 realen Orte aus `StadtConnect/data/catalog.json` als initiale Produktivdaten. Halte Demo-Konten und Demo-Aktivitäten aus der Produktivdatenbank.
- Erlaube die Registrierung ausschließlich mit zugelassenen Hochschul-E-Mail-Adressen. Berücksichtige dabei FR-18 und FR-21, sobald Registrierung beziehungsweise E-Mail-Verifizierung beauftragt werden.
- Halte Secrets aus dem Repository und aus Logs. Verwende lokale, ignorierte Konfigurationsdateien oder Laufzeitvariablen für Zugangsdaten.

## Tests und Review

- Teste jede Änderung. Verwende `make check` und die passenden Ziele aus [der README](README.md#make-befehle). Führe für Änderungen über mehrere Schichten die davon betroffenen Prüfungen bis zum Browser aus. Schwäche Tests nie ab, um Fehler zu verdecken. Dokumentiere Fehlschläge und ausgefallene Prüfungen.
- Die Backend-Geschäftslogik braucht mindestens 80 Prozent Zeilenabdeckung aus Core-Unit-Tests. `make unit-tests` führt das Coverage-Gate aus. HTML- und JSON-Berichte liegen unter `coverage/backend-unit/`. Unit-Testcode gehört für diese Messung in getrennte `tests.rs`-Dateien. Generierte Berichte und Build-Artefakte bleiben außerhalb von Git. [Messbereich und Prüfungen](testing/README.md)
- Pflege bei funktionalen Änderungen den Bezug zu FR-IDs und zum jeweiligen Slice in der [Testmatrix](testing/requirements.md). Führe für den vollständigen lokalen Testlauf `make test` aus. Externe Live-Tests und bekannte Defekte sind separat dokumentiert.
- Verwende die [Code-Review-Checkliste](testing/review-checklist.md) für Umfang, Architektur, OpenAPI, Sicherheit, Datenschutz, Fehlerbehandlung, Migrationen, Produktivdaten, Testnachweise, Dokumentation und Git-Diff.

## Zusammenarbeit

- Führe Commits, Pushes und Merges ausschließlich nach ausdrücklichem Auftrag aus.
- Erstelle nach jeder größeren Aufgabe einen Abschlussbericht auf Deutsch mit Änderungen, Prüfergebnissen, offenen Punkten und Abweichungen.
