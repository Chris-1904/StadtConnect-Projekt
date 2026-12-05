# 7. Verteilungssicht

## 7.1 Lokale Bereitstellung

```mermaid
flowchart LR
    U[Browser auf Entwicklungsrechner] -->|HTTP 127.0.0.1:8000| F
    subgraph H[Docker Host - Compose]
        subgraph N[Compose Netz proxy]
            F[Frontend Container / Nginx]
            B[Backend Container / Rust-Axum]
            F -->|Reverse Proxy /api| B
        end
        subgraph I[Internes Compose Netz data]
            D[(PostgreSQL Container)]
        end
        B -->|SQL / 5432 über data| D
        D --> V[(Named Volume)]
    end
    B -->|HTTPS, je Slice| E[Externe Dienste]
```

| Laufzeitbaustein | Zuordnung und Konfiguration |
|---|---|
| Frontend | Nginx liefert HTML, CSS und JavaScript auf Port 8080 im Container aus. Host-Standard ist Loopback-Port 8000. `/api/` wird an das Backend weitergeleitet. Der Healthcheck lädt `/index.html`. |
| Backend | Axum auf internem Port 8080. `/health` prüft Liveness, `/ready` prüft Datenbank-Readiness und dient Compose als Healthcheck. `/metrics` liegt im internen Netz. JSON-Logs und Umgebungskonfiguration. |
| Datenbank | PostgreSQL, nur im internen Compose-Netz erreichbar; persistentes Named Volume, DB-Health-Check |
| Migrationen | Eingebettete SQLx-Migrationen und idempotente Erstbefüllung beim Start vor Öffnen des HTTP-Listeners. Ein Fehler beendet den Prozess. |

Start aus Projektwurzel: `docker compose up`. Compose wartet über Health Checks auf die Datenbank; der Backend-Start berücksichtigt Migrationen und readiness. Images werden versioniert, möglichst klein und ohne Secrets gebaut. Zugangsdaten werden zur Laufzeit eingebunden, lokale Beispielkonfiguration enthält keine echten Geheimnisse. HTTP ist nur für lokale Entwicklung vorgesehen; Produktion benötigt HTTPS.

Frontend und Backend sind zustandslos hinsichtlich lokaler Nutzersitzungen; persistente Sitzungen und Fachzustand liegen in PostgreSQL. Damit sind zusätzliche Instanzen möglich. Der lokale Compose-Entwurf startet je eine Instanz. Kubernetes, Registry, Produktions-TLS und Release-Automatisierung sind spätere Schritte und nicht Teil dieser lokalen Verteilungssicht. Der lokale Compose-Stack und seine Healthchecks sind umgesetzt und werden mit `make e2e-tests` geprüft. [Lokale Verteilung](../current/README.md#lokale-verteilung)

## 7.2 S1-Betriebsgrenzen und Rollen (Entwurf)

S1.2 sieht getrennte Identitäten für Provisioning, Migration und Anwendung mit separatem Init-Dienst vor. Der laufende Dienst startet nach erfolgreicher Migration mit eingeschränkten App-Grants. Gemeinsamer Sitzungs- und Limitzustand ermöglicht Replikatwechsel ohne lokale Sitzungsbindung. Der geschlossene Betrieb verwendet synthetische Konten und Loopback bzw. eine vorgelagerte Zugangsschranke mit HTTPS. Die öffentliche Bereitstellung folgt erst nach S5 und den vereinbarten Betriebsnachweisen. [Rollen und Startreihenfolge](s1/persistence.md#rollen-und-startreihenfolge) · [Cookie- und Transportprofile](s1/security.md#cookie-und-csrf)
