# Aktuelle Architektur von StadtConnect Mannheim

## Ebene 1 – Systembausteine

```mermaid
flowchart LR
    Browser --> Prototyp[Browser-Prototyp]
    Client[HTTP-Client] -->|GET oder HEAD auf /health| Backend[Rust-Backend]
```

Der bestehende Browser-Prototyp unter `StadtConnect/` betreibt seine Demo-Funktionen eigenständig. Das Rust-Backend läuft als separater Prozess und bietet eine öffentliche HTTP-Bereitschaftsprüfung. [OpenAPI-Vertrag](openapi.yaml)

## Ebene 2 – Backend-Bausteine

```mermaid
flowchart LR
    Server[server] -->|startet| HTTP[adapters::http]
    subgraph Core[core]
        Application[application]
        Domain[domain]
        Ports[ports]
    end
```

| Baustein | Verantwortung in Phase 0.1 |
|---|---|
| `server` | Composition Root. Liest Umgebungsvariablen, startet die Tokio-Laufzeit, bindet den TCP-Listener und übergibt ihn dem HTTP-Adapter. |
| `adapters::http` | Kapselt Axum, den Healthcheck und die HTTP-Antworten. Router-Tests prüfen die dokumentierten Methoden und Antworten. |
| `core::domain` | Modul für spätere Fachmodelle und Regeln. |
| `core::application` | Modul für spätere Anwendungsfälle. |
| `core::ports` | Modul für spätere eingehende Aufrufverträge und ausgehende Dienstverträge. |

Der Healthcheck prüft die HTTP-Erreichbarkeit. Die einzige interne Crate-Abhängigkeit führt von `server` zu `adapters`. `core` besteht zunächst aus Modulgrenzen und bleibt frei von Infrastrukturabhängigkeiten. Sobald ein fachlicher Anwendungsfall hinzukommt, greift der HTTP-Adapter über einen eingehenden Port auf den Kern zu. Die Anwendung nutzt Domäne und ausgehende Ports. Technische Adapter implementieren die ausgehenden Ports, und der Server verdrahtet die Implementierungen. [arc42-Bausteinsicht](../target/05-building-block-view.md)
