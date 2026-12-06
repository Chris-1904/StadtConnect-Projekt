# Code-Review-Checkliste

- [ ] Umfang und Git-Diff passen zum beauftragten Slice. Bestehende Funktionen, Design und Anforderungen bleiben gemäß Auftrag erhalten. Neue Dateien, Abhängigkeiten und Konfiguration sind begründet.
- [ ] Fachlogik bleibt im Core. Adapter implementieren die Ports und behandeln HTTP, SQLx oder externe Dienste. Der Server verdrahtet die Komponenten. Frontend-Aufrufe folgen dem Migrationsstand und der eigenen REST-API.
- [ ] Methoden, Pfade, Status, Header und Antwortschemata stimmen mit OpenAPI überein. Änderungen am Vertrag enthalten passende positive und negative Tests.
- [ ] Sicherheit und Autorisierung werden serverseitig geprüft. Eingaben werden validiert und Ausgaben sicher dargestellt. Für Änderungen an FR-18/19/21 sind Hochschul-Domänen, Mindestalter, Token-Lebenszyklus und Verifikation berücksichtigt.
- [ ] Öffentliche DTOs, Logs und Metriken halten die Datenschutzgrenzen ein. E-Mail und Geburtsdatum bleiben privat. Secrets, rohe Anfrageinhalte und unbeschränkte Label-Werte gelangen weder ins Repository noch in die Telemetrie.
- [ ] Sicherheitskritische Änderungen prüfen den vollständigen betroffenen Datenpfad, Cookie-/CSRF-Grenzen, DB-Rollen und bei gemeinsamem Sicherheitszustand den Instanzwechsel.
- [ ] Fehler sind an der richtigen Schicht abgefangen, stabil abgebildet und diagnostizierbar. Grenzfälle, Timeouts und gegebenenfalls Wiederholung, Parallelität und Wiederherstellung sind geprüft.
- [ ] Migrationen sind versioniert und berücksichtigen bestehenden Datenbestand, Constraints, Transaktionen und wiederholten Start. Der initiale Produktivkatalog verwendet ausschließlich die 25 geprüften Orte aus `catalog.json`. Demo-Konten und Demo-Aktivitäten bleiben aus den Produktivdaten.
- [ ] `make check` und die betroffenen Testebenen sind ausgeführt. Änderungen über mehrere Schichten sind bis zum Browser geprüft. Das Coverage-Gate erreicht mindestens 80 % mit aussagekräftigen Unit-Tests. Fehlgeschlagene oder ausgefallene Prüfungen sind dokumentiert.
- [ ] Nach Abschluss eines Vertical Slice sind `make test`, E2E-Nachweise, Versionsanzeige und Release-Unterlagen gemäß Slice-Plan belegt.
- [ ] Testmatrix, Bausteinsichten, Betriebsdokumentation und OpenAPI entsprechen dem geänderten Stand. Bekannte Fehler und verbleibende Slice-Arbeit sind nachvollziehbar.
