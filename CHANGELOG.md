# Changelog

## [0.2.0] – 2026-12-06

Erster Fullstack-Stand für geschlossene Entwicklung und Tests mit synthetischen Konten.

- Gäste sehen zukünftige Sport- und Lerntreffen mit Kategorie-, Bezirks-, Datums- und Heute-Filtern sowie öffentlichen Details. Kalenderdaten und Formularzeiten beziehen sich auf Europe/Berlin. (FR-01–03)
- Angemeldete Personen erstellen Treffen an einem der 25 realen Katalogorte, treten bei und ziehen die eigene Teilnahme zurück. Der Host belegt bei Anlage atomar einen Platz. PostgreSQL koordiniert konkurrierende Beitritte. (FR-04/05/07/14)
- Registrierung ab 18 für die zwei freigegebenen Hochschul-Domains. Argon2id, Bearer-Login, Reload über HttpOnly-Cookie, Ablauf und Widerruf je Sitzung. (FR-18/19)
- Der Same-Origin-REST-Vertrag umfasst `/api/auth/*`, `/api/meetups*` und den bestehenden Katalog. Die API-Vertragsversion bleibt separat bei `0.6.0`.
- Upgrade ab Phase 0 über acht bestehende SQLx-Migrationen und getrennte Provisioning-, Migrations- und App-Rollen. Vor dem Upgrade den Bestand sichern und dasselbe Projekt und Volume weiterverwenden. [Lokaler Betrieb](README.md#vollständigen-stack-lokal-starten)
- Suche, „Nur freie Plätze“ und „Diese Woche“ wirken auf die geladenen Seiten. E-Mail-Bestätigung und öffentliche Betriebsfreigabe folgen in S5. Externe Kartenkacheln und Overpass unterliegen den bekannten Diensteinschränkungen. [Bekannte Fehler](testing/known-issues.md)
