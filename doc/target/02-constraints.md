# 2. Randbedingungen

## Technische Randbedingungen

| ID | Randbedingung | Herkunft |
|---|---|---|
| C01 | Rust-Backend, PostgreSQL, bestehendes HTML/CSS/JS-Frontend als Ausgangspunkt | plan/slices.md |
| C02 | Frontend kommuniziert nur mit dem eigenen Backend; sämtliche Frontend-Backend-Kommunikation über REST, dokumentiert mit OpenAPI; geschützte Zugriffe mit Bearer-Token | VL06 S.14, VL07 S.29 |
| C03 | Ports & Adapters im Backend; Geschäftslogik bevorzugt im Backend | VL07 S.29 |
| C04 | Lokaler Start mit einem `docker compose up` im Projektwurzelverzeichnis; gemeinsame Dev-Container-Definition; Makefile für Grundaufgaben | VL06 S.14, VL09 S.26 |
| C05 | Keine Secrets im Repository; Konfiguration getrennt vom Code | VL06 S.14 |
| C06 | Frontend und Backend horizontal skalierbar; beide mit Health Checks; Backend loggt strukturiert als JSON auf stdout und stellt `/metrics` bereit | VL09 S.27 |
| C07 | Backend-Geschäftslogik mindestens 80 % Unit-Test-Coverage; `make unit-tests` mit Coverage-Bericht; automatisierte E2E-Tests der wichtigsten Use Cases, Testpläne unter `testing/` mit FR-Referenzen; `make e2e-tests` | VL08 S.30 |
| C08 | Run-Container gemäß Best Practices: kleine Images, feste Versionen, keine Secrets, Non-Root soweit möglich; Container Registry | VL09 S.6,26 |
| C09 | Später: Kubernetes im Team-Namespace, Continuous Delivery, Release je Slice, `make release` (SemVer, Changelog, E2E-Bericht), `make deploy`, sichtbare Release-Version im Frontend, `make update` für Minor-Versionen mit erfolgreichen Builds/Tests | VL09 S.26–28 |

## Organisatorische Randbedingungen

- Main-based development über Gitty-Issues und PRs; kein direkter Push auf main; Branch-Namen gemäß AGENTS.md; standardisierte Reviews je Issue; Squash Merge; Experiment-Branches erhalten.
- Kleine Vertical Slices mit eigenständigem Nutzerwert. S1 liefert das MVP. Die Pflichtprüfungen und Reviews folgen dem [Testplan](../../testing/README.md).
- Zielarchitektur unter `doc/target/`; aktuelle Architektur unter `doc/current/` stets aktuell, dort zweistufige Bausteinsicht mit Beschreibungen und aktuelle OpenAPI-Spezifikation. Quellcodeordner entsprechen der Bausteinsicht.
- Repository minimal halten. Nicht umsetzbare Vorgaben mit dem Dozenten besprechen.

## Fachliche Randbedingungen

- Zielgruppe für S1 sind Studierende der TH Mannheim ab 18. Gäste dürfen Treffen und Orte ohne Konto ansehen. Die Registrierung vergleicht die E-Mail-Domain exakt mit der konfigurierten Freigabeliste für `stud.th-mannheim.de` und `stud.hs-mannheim.de`. Bis zur Bestätigung in S5 (FR-21) gilt der geschlossene Entwicklungs- und Testbetrieb mit synthetischen Konten. Die Domain-Freigabe weist keine Immatrikulation nach. [S1-Geschäftsregeln](s1/README.md#verbindliche-geschaeftsregeln)
- Geprüfte, kostenlose Sport- und Lernorte in Lindenhof, Neckarau und Rheinau; MVP startet mit 25 geprüften Seed-Orten. Unbelegte Ortsdetails werden nicht erfunden.
- E-Mail und Geburtsdatum niemals öffentlich (FR-20); kein Buchungs- oder Vereinssystem.
- Offene Anforderungen laut Anforderungsliste: Moderation von Meldungen, Benachrichtigungen und Barrierefreiheit der Orte. Nicht als beschlossen behandeln.
