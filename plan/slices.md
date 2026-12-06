# Vertical Slices – StadtConnect Mannheim

Zielarchitektur laut Boundary Conditions: **Rust-Backend** (REST, OpenAPI, Bearer-Auth, Ports & Adapters), PostgreSQL, bestehendes HTML/JS-Frontend, Start mit `docker compose up`, Makefile, Dev-Container.
Jeder Slice geht durch alle Schichten (DB → Rust-API → Frontend) und liefert allein nutzbaren Mehrwert.

| # | Slice (Milestone) | Nutzerwert | FR | Abhängig von |
|---|---|---|---|---|
| **S1** | **Treffen anlegen und mitmachen (MVP)** | Studierende:r legt ein Treffen an einem realen Ort an, andere finden es und treten bei | FR-01, 02 (einschließlich „Heute“), 03, 04, 05, 07, 14, 18, 19 | – |
| S2 | Orte entdecken | Karte mit Filtern und Ortsdetails samt geplanten Treffen | FR-15, 16 | S1 |
| S3 | Treffen verlässlich organisieren | Mindestteilnehmerzahl, Warteliste, Bearbeiten, Absagen, „Meine Treffen“ | FR-06, 08, 09, 10, 13 | S1 |
| S4 | Spontan teilen | Teilen-Link, Kalenderexport | FR-11, 12 | S1 |
| S5 | Vertrauen und Profil | Hochschul-E-Mail bestätigen, Profil mit Sichtbarkeit, Melden | FR-20, 21, 23 | S1 |
| S6 | Aktuelle Orte aus OSM | Periodischer Overpass-Import im Backend | FR-17 | S2 |
| S7 | Gruppen | Wiederkehrende Treffen einer festen Runde | FR-22 | S3 |
| S8 | Kurznachrichten | Nachrichten an Teilnehmende eines Treffens | FR-24 | S1 |

## S1-Arbeitspakete

Die [S1-Grundlagen](../doc/target/s1/README.md) halten die Geschäftsregeln und den getrennten REST-Entwurf fest. [S1.2–S1.8](s1.md) definieren Abhängigkeiten, Abnahmekriterien und Release-Voraussetzungen. Bis zur E-Mail-Bestätigung in S5 gilt der geschlossene Entwicklungs- und Testbetrieb mit synthetischen Konten.

## Übergang zu S2

S2 verwendet den S1-Katalog mit seinen 25 IDs und die öffentliche Treffensliste als fachliche Grundlage. Zuerst FR-15/16 und den Umgang mit fehlenden Ortsangaben abgleichen. Danach den REST-Vertrag für Ortsdetails und ortsbezogene kommende Treffen festlegen, den bestehenden Karten- und Detailfluss anbinden und die Nachweise für Desktop, Mobilansicht, Filter und leere oder unbekannte Ortsangaben ergänzen. Die öffentliche Betriebsfreigabe bleibt an S5 gebunden. [S1-Abnahme](../testing/s1-acceptance.md)

## Reihenfolge und Begründung (mit KI erarbeitet und kritisch geprüft)
- **Erster Entwurf der KI:** S1 = „Orte entdecken“, weil es ohne Konto auskommt und am wenigsten riskant ist.
- **Verworfen**, weil eine Ortskarte keinen eigenständigen Mehrwert gegenüber Google Maps bietet und das Feedback der Dozierenden ausdrücklich „Treffen/Organisation“ in den Fokus stellt. Der Kern des Produkts ist das Zusammenbringen von Menschen.
- **MVP neu:** Treffen anlegen und beitreten. Der Ortskatalog ist darin nur Seed-Daten (25 geprüfte Orte aus `catalog.json`) ohne Karte. Registrierung/Login gehören dazu, weil Beitreten eine Identität braucht.
- **Danach** S2–S4 nach Nutzerwert für den Kernablauf; S5 vor öffentlichem Einsatz; S6–S8 Ausbau. Chat zuletzt, weil Messenger den Bedarf weitgehend abdecken.
