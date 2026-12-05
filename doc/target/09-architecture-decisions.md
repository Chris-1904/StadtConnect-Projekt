# 9. Architekturentscheidungen

ADRs dokumentieren Kontext, Entscheidung, Begründung/Alternativen und Konsequenzen. Projektvorgaben sind von neuen Vorschlägen getrennt; letztere sind vor Umsetzung im Team zu bestätigen.

| ADR | Status | Kontext und Entscheidung | Begründung / Alternativen | Konsequenzen |
|---|---|---|---|---|
| 001 Backend | Projektvorgabe | Rust; Axum als interaktiv gewähltes REST-Framework | Rust bereits festgelegt; Axum bietet Routing und Middleware; Alternative Actix Web | Rust-Kenntnisse nötig; Framework bleibt im Inbound Adapter |
| 002 Architektur | Vorgabe + Vorschlag | Ports & Adapters als modularer Monolith | Vorgabe; Monolith vermeidet verteilte Transaktionen und Betriebsaufwand gegenüber Microservices | Fachgrenzen und Ports müssen gepflegt werden; drei Workspace-Crates core, adapters, server erzwingen die Abhängigkeitsrichtung |
| 003 Persistenz | Projektvorgabe + Vorschlag | PostgreSQL mit SQLx und Migrationen | Relationen zwischen Konten, Treffen und Teilnahmen; Transaktionen sichern Kapazität; Alternativen SQLite / Dokumentendatenbank, SQLx statt ORM | DB-Betrieb und SQL-Kenntnisse erforderlich; austauschbarer Adapter |
| 004 Frontend | Projektvorgabe | HTML/CSS/JavaScript und Leaflet übernehmen | Bestehender Prototyp nutzbar; kein Framework-Wechsel zu React/Vue nötig | Refactoring der Demo-Logik erforderlich; lokale Assets statt CDN |
| 005 API | Dozentenvorgabe | REST/JSON mit OpenAPI; geschützte Endpunkte mit Bearer | Einheitlicher Vertrag; direkte externe Browser-Aufrufe ausgeschlossen | API-Versionierung und konsistente Fehler; OpenAPI in doc/current bei Umsetzung aktuell halten |
| 006 Authentifizierung | Vorschlag | Opaque befristete Bearer-Tokens, serverseitig gehashte Sessions in PostgreSQL; Argon2id für Passwort-Hashes | Gegenüber JWT unmittelbarer Widerruf beim Logout und einfache zentrale Session-Verwaltung | DB-Zugriff pro Authentifizierung; Token-Lebensdauer noch festzulegen; keine Tokens in Logs, Browser hält Token möglichst nur im Speicher |
| 007 Lokales Deployment | Vorgabe + Vorschlag | Docker Compose, Nginx als statischer Webserver/Reverse Proxy, Backend und DB getrennt | Reproduzierbar, same-origin API, geringer Aufwand; Alternative Frontend durch Axum ausliefern | Drei Dienste konfigurieren; Health Checks, Volumes und spätere Skalierung berücksichtigen |
| 008 Geodaten | Vorgabe + Vorschlag | S1 geprüfte Seed-Daten, S2 Kartenkacheln über Backend, S6 periodischer Overpass-Import | Externe Aufrufe nur serverseitig; Kernfunktion unabhängig von Live-Import | Anbieterbedingungen, Attribution und Limits beachten; Importfehler behandeln; Kachel-Anbieter offen |
| 009 Konsistenz | Vorschlag | Atomare DB-Transaktionen und eindeutige Constraints für Teilnahmen; Zeilensperre pro Treffen (`SELECT FOR UPDATE`) | Verhindert Überbuchungen bei parallelem Zugriff gegenüber reiner Frontend-Prüfung | Integrationstests für konkurrierende Beitritte; UnitOfWork-Port trägt Transaktionen über Repositories; Transaktionen kurz halten |

Offen: konkrete Bibliotheks-/Image-Versionen, Kartenkachel-Anbieter, E-Mail-Anbieter, Token-Laufzeit, Moderationsprozess und Benachrichtigungen. Keine dieser offenen Fragen wird als bereits implementiert dargestellt.

Die API-Pfade aus der Single-Prompt-Version werden als Zielentwurf übernommen. Der Nginx-Proxy bewahrt dieselbe Origin wie die Alternative der direkten Auslieferung durch Axum, ermöglicht aber getrennte Skalierung. Ein Prozess-Mutex für Kapazitätsprüfungen wird verworfen, da er mehrere Instanzen nicht synchronisiert.
