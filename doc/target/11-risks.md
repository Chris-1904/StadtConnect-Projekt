# 11. Risiken und technische Schulden

## 11.1 Risiken

| ID | Risiko | Wahrscheinlichkeit / Auswirkung | Maßnahme |
|---|---|---|---|
| R-01 | Lernkurve Rust (async, Traits, sqlx) verzögert S1 | hoch / hoch | Backend-Skelett zuerst (Issue #26), kleine Issues, Muster für einen Endpunkt vorgeben und dann kopieren |
| R-02 | Umbau von `app.js` von synchronem `localStorage` auf asynchrone API-Aufrufe bricht Ansichten | mittel / mittel | Pro Slice umstellen (Issues #33–#35), vorhandene Playwright-Tests gegen `docker compose` weiterverwenden |
| R-03 | Öffentliche Overpass-Instanzen bleiben unzuverlässig (Prototyp: HTTP 406/429/502) | hoch / niedrig | Seed aus `catalog.json` bleibt der Grundbestand, Import ist optional und fehlertolerant (ADR-008) |
| R-04 | Bearer-Token im Browser ist bei XSS gefährdet | niedrig / hoch | Sichere Texteinbettung, Content-Security-Policy, Bearer im Arbeitsspeicher, kurzer Bearer und zentraler Widerruf. Same-Origin-XSS kann weiterhin im Browser Restore auslösen. [S1-Sicherheitsentwurf](s1/security.md) |
| R-05 | `openapi.yaml` und Implementierung laufen auseinander | mittel / mittel | Vertragstests und projektspezifische Review-Checkliste (ADR-005) |
| R-06 | Gemeldete Inhalte werden nicht bearbeitet, weil keine Moderation festgelegt ist | mittel / mittel | Offener Punkt in den Anforderungen. Meldungen werden gespeichert , Prozess vor öffentlichem Einsatz klären |
| R-07 | Missbrauch durch Selbstauskunft „Studierende:r“ bis zur E-Mail-Bestätigung (S5) | mittel / mittel | Bis S5 geschlossener Entwicklungs- und Testbetrieb mit synthetischen Konten. E-Mail-Besitz und aktuelle Immatrikulation sind getrennte Nachweise. [S1-Abgleich](s1/README.md#ausgangslage-und-anforderungsabgleich) |

| R-08 | Der Unterschied zwischen `201` und `409` an der Registrierung erlaubt Account-Enumeration. | Im geschlossenen Betrieb begrenzt. Bei öffentlichem Betrieb datenschutzrelevant. | Quoten bremsen Versuche. Eine generische E-Mail-gestützte Antwort und die Missbrauchsgrenzen vor der öffentlichen S5-Freigabe bewerten. [S1-Sicherheit](s1/security.md) |

## 11.2 Technische Schulden und Inkonsistenzen (Ist)

| ID | Befund | Vorschlag |
|---|---|---|
| TD-01 | Früherer Makefile-Platzhalter ist durch ausführbare Prüfziele einschließlich Coverage ersetzt. | Release- und Deployment-Ziele bleiben Folgearbeit. |
| TD-02 | `compose.yaml` enthält drei Laufzeit- und zwei Init-Dienste. Zwei Backend-Replikate teilen die S1.2-Registrierungsquoten. | Produktionsverteilung und öffentliche Betriebsgrenzen separat prüfen. |
| TD-03 | Der Rust-Workspace liegt unter `src/backend/`. Der Prototyp bleibt unter `StadtConnect/`. | Frontend-Struktur und Datenzugriff bei der Migration pro Slice überführen. |
| TD-04 | Prototyp-Funktionen ohne FR: „Treffen erneut planen“ (Issue #10), Filter „Diese Woche“ (Issue #6), Chats für Gruppen, Demo-Sicherung und Profilwechsel | Erneut planen und „Diese Woche“ bleiben Frontend-Komfort. Demo-Sicherung und Profilwechsel entfallen mit FR-19. Gruppenchats nur, falls FR-24 erweitert wird |
| TD-05 | `app.js` vereint Ansicht, Router und Datenhaltung | Datenzugriff in `api.js` auslagern (Abschnitt 5), weitere Aufteilung nur bei Bedarf |
| TD-06 | Bezirkslisten und die erwartete Anzahl der Grenzobjekte sind in S1 zur Laufzeit fest hinterlegt. | S2 bezieht Namen und Grenzen aus demselben datengetriebenen Verzeichnis. S6 ordnet neue Orte serverseitig zu. [S2-Entwurf](../../plan/s2.md#architektur-und-vorbereitung-auf-ganz-mannheim) |
| TD-07 | Nginx erfasst Proxy-`5xx` als datensparsame JSON-Ereignisse. Proxy-Antworten bleiben außerhalb der Axum-Telemetrie. | Für den späteren Betrieb Alerts und Sammlung der Nginx-Ereignisse planen. [Nginx-Fehlerlogging](../current/README.md#betriebsfehler-am-nginx-proxy) |
| TD-08 | Der Demo-Kalenderexport maskiert Semikolons fehlerhaft. | Fehler und strengen Regressionstest in S4 berücksichtigen. [Bekannte Fehler](../../testing/known-issues.md) |
