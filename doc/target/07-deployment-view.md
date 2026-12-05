# 7. Verteilungssicht

## 7.1 Lokale Bereitstellung

```mermaid
flowchart LR
    U[Browser auf Entwicklungsrechner] -->|HTTP localhost:8080| F
    subgraph H[Docker Host - Compose]
        subgraph N[Compose Netzwerk]
            F[Frontend Container / Nginx]
            B[Backend Container / Rust-Axum]
            D[(PostgreSQL Container)]
            F -->|Reverse Proxy /api| B
            B -->|SQL / 5432 intern| D
        end
        D --> V[(Named Volume)]
    end
    B -->|HTTPS, je Slice| E[Externe Dienste]
```

| Laufzeitbaustein | Zuordnung und Konfiguration |
|---|---|
| Frontend | Statische HTML/CSS/JS-Dateien in Nginx (Vorschlag); Host-Port 8080; `/api` wird an Backend weitergeleitet; Health Check auf statische Ressource |
| Backend | Rust-Binary mit Axum; interner HTTP-Port 8080 (Vorschlag); `/health` für Bereitschaft, `/metrics`, JSON-Logs auf stdout; Konfiguration über Umgebung |
| Datenbank | PostgreSQL, nur im internen Compose-Netz erreichbar; persistentes Named Volume, DB-Health-Check |
| Migrationen | Geplant als kontrollierter einmaliger Startschritt vor Freigabe des Backends; bei Fehler nicht ready |

Start aus Projektwurzel: `docker compose up`. Compose wartet über Health Checks auf die Datenbank; der Backend-Start berücksichtigt Migrationen und readiness. Images werden versioniert, möglichst klein und ohne Secrets gebaut. Zugangsdaten werden zur Laufzeit eingebunden, lokale Beispielkonfiguration enthält keine echten Geheimnisse. HTTP ist nur für lokale Entwicklung vorgesehen; Produktion benötigt HTTPS.

Frontend und Backend sind zustandslos hinsichtlich lokaler Nutzersitzungen; persistente Sitzungen und Fachzustand liegen in PostgreSQL. Damit sind zusätzliche Instanzen möglich. Der lokale Compose-Entwurf startet je eine Instanz. Kubernetes, Registry, Produktions-TLS und Release-Automatisierung sind spätere Schritte und nicht Teil dieser lokalen Verteilungssicht. Die konkrete Compose-Datei und Health Checks sind noch nicht implementiert oder getestet.
