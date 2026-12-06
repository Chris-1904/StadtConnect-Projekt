# Soll-Ist-Abgleich mit arc42

Stand S1.8 · Produktversion 0.2.0. Referenzen sind die [Zielarchitektur](../target/README.md), die [Ist-Bausteinsicht](README.md), die [Anforderungen](../../requirements/functional-requirements.md) und die [Vertical-Slice-Planung](../../plan/slices.md).

| arc42-Sicht | Nachweis in der Implementierung | Verbleibender Zielumfang |
|---|---|---|
| 2 · Randbedingungen C01–C03 | Rust, Axum und SQLx sind über Ports und Adapter getrennt. Katalog, Konto, Sitzungen, Treffen und Teilnahme nutzen die eigene REST-API. | Kartenkacheln kommen im Normalbetrieb weiterhin direkt von CARTO. Ortsintegration folgt in S2. |
| 2 · C04/C05 | Compose, Makefile und Dev-Container sind vorhanden. PostgreSQL- und Serverkonfiguration kommen zur Laufzeit aus der Umgebung. `.env` ist von Git und Image-Kontext ausgeschlossen. | Produktive Secret-Verteilung und spätere Build-/Betriebsprozesse. |
| 2 · C06/C08/C09 | Healthchecks und gefilterte JSON-Logs. Gepinnte Basisimages, getrennte Init-Dienste und zwei geprüfte Backend-Replikate. Lokales Release-Paket und sichtbare Version sind umgesetzt. | Registry, Produktions-TLS, Kubernetes, Continuous Delivery und Updates folgen. |
| 2 · C07 | Unit-Coverage des Core mit HTML, JSON und automatischer 80-Prozent-Grenze. Lokale Pflichtprüfungen, externe Live-Diagnosen und FR-Testpläne sind getrennt. | E2E-Nachweise zu den wichtigsten fachlichen Use Cases wachsen mit den Slices. |
| 5 · Ebene 1 | Nginx liefert die Oberfläche und leitet `/api/` an Axum weiter. PostgreSQL ist für die S1-Daten maßgeblich. | Eigener Kartenkachelzugriff in S2, E-Mail-Dienst in S5 und Overpass-Job in S6. |
| 5 · Ebene 2 Backend | `server` verdrahtet Pool, HTTP-, Krypto- und PostgreSQL-Adapter. Der Core enthält Katalog-, Konto-, Sitzungs-, Treffens- und Teilnahme-Anwendungsfälle. | Neue Domänenmodule und Ports entlang der weiteren Slices ergänzen. |
| 5 · REST | Implementiert sind Katalog-, Auth-, Treffens- und Teilnahmeoperationen sowie die technischen Endpunkte. [HTTP-Vertrag und Erreichbarkeit](README.md#http-vertrag-und-erreichbarkeit) | Ortslistenfilter und Ortsdetails in S2 und weitere Operationen nach Slice-Plan. |
| 6 · Laufzeit | Registrierung, Login, Reload, Logout, Katalog, Gastansichten, Anlage und Teilnahme sind verdrahtet. Bei DB-Verlust bleibt Liveness erreichbar und DB-abhängige Pfade liefern 503. | Import und weitere fachliche Sequenzen folgen. |
| 7 · Verteilung | `proxy` zwischen Nginx und Backend, internes `data` zwischen Backend und PostgreSQL, Host-Frontend an Loopback, persistentes Standard-Volume, temporäre Datenbank für Tests. Dev-Container mit eigenem Docker-Dienst. | Produktive Topologie und horizontalen Betrieb separat prüfen. |
| 8 · Domäne und Daten | PostgreSQL hält 25 reale Seed-Orte, Konten, Sitzungs- und Token-Digests, gemeinsame Quoten, Treffen und Teilnahmen. | Übrige Tabellen und Beziehungen folgen mit ihren Slices. |
| 8 · Sicherheit, Fehler und Datenschutz | S1 prüft Bearer-Identität, CSRF und Sitzungen, setzt RFC-9457-Fehler ein und begrenzt öffentliche Kontofelder auf den Host-Anzeigenamen. | Öffentliche Profil-DTOs, Verifizierung und Sicherheitsbetrieb vor öffentlicher Freigabe in S5. |
| 8 · Geodaten und Bedienung | Lokal ausgelieferte Bibliotheken und Quellen, Karte und geprüfte Ortsdetails im Prototyp. Browser-Tests prüfen Filter, responsive Ansichten, Tastaturabläufe und lokale Fehlerfälle. | API-gestützte Ortsdetails und Karte sowie Import und Herkunftsaktualisierung in S2/S6. Künftige Formulare brauchen API-Fehler und Feldzustände. |
| 9 · Entscheidungen | ADR-001 bis ADR-005 tragen die Foundation, ADR-007 die lokale Verteilung und ADR-008 den Seed. ADR-010 und ADR-011 halten HTTP-Beobachtbarkeit und Coverage fest. | Die S1-Geschäftsregeln und geplanten technischen Maßnahmen sind in den Ziel-ADRs festgehalten. ADR-008 enthält die offenen Karten- und Importentscheidungen. [S1-Entwurf](../target/s1/README.md) |
| 11 · Risiken und technische Schulden | Vertragstests prüfen die vorhandenen Operationen. CARTO und Overpass haben dokumentierte Diensteinschränkungen. | Versionierung der Ortsdaten, Overpass, Kalenderexport, Moderation und Maßnahmen für eine öffentliche Bereitstellung. |

## Quellcode und Abhängigkeitsrichtung

Die Crate-Manifeste bestätigen `server → adapters → core` und `server → core`. Innerhalb des Core importiert die Anwendung die Ports und Domänenmodelle. Die Port-Signaturen beziehen sich auf die Domäne. Der PostgreSQL-Adapter verwendet Domänenobjekte und die Katalogregel und implementiert den ausgehenden Leseport. Die HTTP-Schicht greift auf den eingehenden Port zu. Ihr Readiness-Callback verbindet die technische HTTP-Prüfung über den Composition Root mit der PostgreSQL-Abfrage. Diese Prüfung berührt den Katalog-Anwendungsfall nicht.

Die Nginx-, Compose- und Router-Konfiguration bestimmt die tatsächlich erreichbaren Pfade. `/health`, `/ready` und `/metrics` sind vom fachlichen Proxy-Pfad `/api/` getrennt. Die Testmatrix beschreibt die Detailnachweise und offenen fachlichen Prüfungen. [FR-Testmatrix](../../testing/requirements.md)
