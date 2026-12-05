# S1 · Fachliche Grundlagen

S1 umfasst FR-01, FR-02, FR-03, FR-04, FR-05, FR-07, FR-14, FR-18 und FR-19. Die beschlossenen Geschäftsregeln stehen auf dieser Seite. Als **Vorschlag** gekennzeichnete Festlegungen und die referenzierten technischen Entwürfe werden vor dem jeweiligen Implementierungspaket abgestimmt.

- [REST-Vertrag](api.md) und [OpenAPI-Entwurf](openapi.yaml)
- [Sicherheitskonzept](security.md)
- [Persistenz, Datenbankrechte und Core-Module](persistence.md)
- [Pakete S1.2 bis S1.8 und Release](../../../plan/s1.md) und [Abnahmekriterien](../../../testing/s1-acceptance.md)

## Fortschritt

S1.2 setzt FR-18 als Registrierungs-API mit persistenten Konten im geschlossenen Betrieb um. [Implementierte Architektur](../../current/README.md) · [Implementierter REST-Vertrag](../../current/openapi.yaml) · [Abnahme je Paket](../../../plan/s1.md)

## Ausgangslage und Anforderungsabgleich

Historischer Ausgangspunkt von S1.1 ist der Foundation-Merge `a114a25`. Der Rust-Workspace enthält `core`, `adapters` und `server`. Axum registriert GET und HEAD für `/api/places`, `/health`, `/ready` und `/metrics`. Nginx reicht den fachlichen API-Pfad unter derselben Origin weiter. PostgreSQL hat die fachliche Tabelle `places` mit dem idempotenten Import der 25 realen Katalogorte. Serverstart und Betrieb verwenden derzeit denselben DB-Pool. Konten, Treffen und Teilnahmen des HTML/JS-Prototyps sind browserlokale Demo-Funktionen. Die Phase-0.7-Browserprüfungen dafür belegen die Oberfläche und getrennt den echten Katalogabruf. [Ist-Architektur](../../current/README.md) · [Implementierter Vertrag](../../current/openapi.yaml) · [Phase-0.7-Abnahme](../../../testing/phase-0.7-abnahme.md)

| FR | S1-Geltung | Präzisierung gegenüber Foundation und Prototyp |
|---|---|---|
| FR-01 | Gast sieht kommende Sport- und Lerntreffen. | Bereits begonnene Treffen entfallen aus der regulären Liste. Ausgebuchte zukünftige Treffen bleiben sichtbar. Die Liste liest serverseitig gespeicherte Treffen. |
| FR-02 | Kategorie, Stadtbezirk, Datum und „Heute“ gehören vollständig zu S1. | Filter verwenden Kalenderdaten in Europe/Berlin. Phase 0.7 hat die frühere Verschiebung von „Heute“ bereits korrigiert. |
| FR-03 | Gast sieht Ort, Zeit, Treffpunkt, freie Plätze, Host und Niveau bzw. Lernthema. | Vom Host erscheint ausschließlich der Anzeigename. Der API-Entwurf unterscheidet reguläre Übersicht und ID-basierte Details. |
| FR-04 | Angemeldete Person tritt vor Beginn bei, solange ein Platz frei ist. | Die DB koordiniert konkurrierende Beitritte. Ein volles Treffen liefert in S1 einen Konflikt. Die Warteliste folgt in S3 (FR-06). |
| FR-05 | Angemeldete Person zieht ihre eigene Teilnahme vor Beginn zurück und gibt den Platz frei. | Die Gastgeberteilnahme ist Teil des Treffens. Die Ausnahme begrenzt den Teilnehmerablauf aus FR-05. Die Gastgeberaktion „Absagen“ folgt mit FR-10 in S3. |
| FR-07 | Angemeldete Person legt ein Sport- oder Lerntreffen an einem bestehenden Katalogort an. | Start und Treffpunkt sind Pflicht, Ende ist optional. Der Host belegt bei Anlage atomar einen der 2 bis 50 Plätze. |
| FR-14 | Der vorhandene persistente Katalog dient als Auswahl und Referenz. | S1 verbindet Ortsauswahl und Treffenspeicherung. Karte und Ortsdetailintegration folgen in S2 (FR-15/16). |
| FR-18 | Registrierung mit Anzeigename, zulässiger Hochschul-E-Mail, Geburtsdatum und Passwort ab 18. | Die Demo verwendet lokale Profile ohne Passwort. S1 führt echte Kontologik ausschließlich für synthetische Konten im geschlossenen Betrieb ein. |
| FR-19 | Bearer-Login und Logout der aktuellen Sitzung. | Reload erhält die Sitzung bis zum Ablauf. Das aktualisiert die frühere arc42-Annahme eines erneuten Logins nach Reload. |

Der Prototyp erlaubt im Kapazitätsformular 1 bis 200 Teilnehmende, verwendet die Browserzeit und kann weitere Demo-Profilfelder öffentlich anzeigen. Diese Verhaltensweisen weichen von den S1-Regeln ab. Die fachliche UI und die Testdaten werden mit der Integration angepasst. Das visuelle Design ist dabei die Vorlage. Die frühere arc42-Startfolge mit einem Migrations- und App-Pool beschreibt die Foundation. Die Phase-0.7-Vorschläge zu Token-Ausgabe nur beim Login und zum vollständigen Testlauf pro Paket werden durch Restore und die vereinbarte gestufte Prüfstrategie fortgeschrieben. [Prüfstrategie](../../../testing/README.md#pruefstrategie-je-aenderung)

FR-21 bleibt als funktionale Anforderung in S5. Die in Phase 0.7 und im Slice-Plan festgelegte E-Mail-Bestätigung vor einem öffentlichen Einsatz bleibt verpflichtend, auch wenn FR-21 in der Prioritätenliste als Kann-Anforderung geführt wird. Die Domain-Freigabe weist weder den Besitz des Postfachs noch eine aktuelle Immatrikulation nach. Ein Bestätigungslink weist zunächst nur Zugriff auf das Postfach nach. Ein etwa erforderlicher weitergehender Nachweis der Studierendeneigenschaft bleibt für S5 zu klären. FR-20 bleibt vollständig in S5. Die Sichtbarkeitsoptionen des Demo-Profils gelten im S1-Kontomodell nicht. Die [funktionalen Anforderungen](../../../requirements/functional-requirements.md) gelten einschließlich der späteren Slices.

<a name="verbindliche-geschaeftsregeln"></a>

## Verbindliche Geschäftsregeln

| Bereich | Regel |
|---|---|
| Zielgruppe und Betrieb | Zielgruppe sind zunächst Studierende der TH Mannheim ab 18. Bis zur E-Mail-Bestätigung in S5 bleibt der Betrieb auf geschlossene Entwicklung und Tests mit synthetischen Konten beschränkt. |
| E-Mail | Konfigurierbare Freigabeliste mit den zugelassenen Domains `stud.th-mannheim.de` und `stud.hs-mannheim.de`. Die geparste Domain wird exakt mit einem Eintrag verglichen. Fremde Domains, Subdomains und ähnlich geschriebene Domains sind ausgeschlossen. Die Mailbox wird außen getrimmt und vollständig ASCII-kleingeschrieben. Punkte und Plus-Aliasse bleiben Bestandteil der Kontoidentität. |
| Alter | Mindestalter 18 anhand des aktuellen Berliner Kalenderdatums. Geburtsdatum ist ein Kalenderdatum, unabhängig von der Browserzeitzone. |
| Passwort | 15 bis 128 Zeichen. Sonderzeichen, Großbuchstaben und Zahlen sind optional. Argon2id mit individuellem Salt. |
| Sichtbarkeit | Als öffentliches Kontofeld erscheint ausschließlich der Anzeigename. E-Mail und Geburtsdatum sind privat. |
| Sitzungen | Opaque, kryptografisch zufällige Bearer-Tokens, zentral widerrufbar. PostgreSQL speichert Token nur als Digest. Pro Konto höchstens fünf aktive Sitzungen mit je 24 Stunden absoluter Laufzeit. Logout widerruft nur die aktuelle Sitzung. Seitenreload erhält die Sitzung bis zu deren Ablauf. Der Browser speichert Bearer-Tokens ausschließlich im Arbeitsspeicher. |
| Treffen | Art Sport oder Lernen, Titel, existierender Katalogort, Start und Treffpunkt sind Pflicht. Ein angegebenes Ende liegt strikt nach dem Start. API-Zeitpunkte werden eindeutig in UTC übertragen. |
| Plätze | Kapazität 2 bis 50 einschließlich Host. Der Host ist ab Erstellung erster bestätigter Teilnehmer und kann seine Teilnahme nicht zurückziehen. Andere Konten können vor Beginn einmal beitreten und ihre eigene Teilnahme vor Beginn zurückziehen. Parallele Beitritte respektieren die Kapazität. |

## Zeitregeln

- Der fachliche Tag ist `Europe/Berlin`. Der Core verwendet eine injizierbare Uhr und IANA-Zeitzonenregeln. Alter und Listenvorschau verwenden pro Vorgang einen festen Zeitwert. Bei Mutationen entscheidet die Zeit nach Sperrerwerb an der fachlichen Entscheidungsstelle. Startgleichheit zählt als begonnen. Damit gilt für Liste und Teilnahme jeweils `startsAt > jetzt`.
- `date` ist ein lokales Datum `YYYY-MM-DD`. `today=true` bestimmt dieses Datum serverseitig aus dem Berliner Kalendertag. Beide Filter schneiden den Bereich von lokaler Mitternacht einschließlich bis zur nächsten lokalen Mitternacht ausschließlich mit der Bedingung für zukünftige Treffen. Die Grenzen werden einzeln in UTC umgerechnet. Zeitumstellungstage haben 23 oder 25 Stunden. Für den 29. März 2026 gilt `[2026-03-28T23:00:00Z, 2026-03-29T22:00:00Z)`. Für den 25. Oktober 2026 gilt `[2026-10-24T22:00:00Z, 2026-10-25T23:00:00Z)`.
- Lokale Formulareingaben beziehen sich auf Berlin, unabhängig von der Systemzeitzone des Browsers. Im Frühjahr existiert etwa `2026-03-29 02:30` nicht. Das Formular verlangt eine gültige Eingabe. Im Herbst hat etwa `2026-10-25 02:30` zwei Ergebnisse. Nutzer wählen explizit MESZ (`00:30Z`) oder MEZ (`01:30Z`). Der Client übermittelt den gewählten UTC-Zeitpunkt. Ende und Start werden als Instants verglichen. Die lokale Uhrzeitanzeige kann dabei zweimal denselben Wert zeigen.
- Kalenderdaten werden gregorianisch validiert. Der 29. Februar existiert in Schaltjahren, etwa 2000, und entfällt etwa 2100. Zukünftige Geburtsdaten sind ungültig. Eine Person mit Geburtstag an diesem Berliner Kalendertag ist ab Mitternacht volljährig, sofern der 18. Geburtstag erreicht ist. Für am 29. Februar Geborene gilt in Nichtschaltjahren der 1. März als Altersstichtag. Beispiel `2008-02-29` → `2026-03-01`.
- Sitzungsdauer ist eine verstrichene Dauer von 86 400 Sekunden ab Ausstellung. Ein Berliner Sommerzeitwechsel ändert sie nicht. `now >= expiresAt` beendet die Gültigkeit. UTC-Syntax und Präzision sind im [API-Entwurf](api.md#konventionen) beschrieben.

## Abstimmung je Paket

| Vorschlag oder offene Entscheidung | Entscheidung spätestens |
|---|---|
| Kontodatenaufbewahrung und Umgang mit Account-Enumeration im öffentlichen Betrieb | Vor Freigabe mit S5. Im geschlossenen S1.2-Betrieb liefern Dubletten `409 EMAIL_ALREADY_REGISTERED` mit allgemeiner Meldung und ohne Kontodaten. |
| Bearer-Laufzeit, Cookie- und CSRF-Mechanik, Ablehnung der sechsten Anmeldung, Quoten und Datenbankrollen | Rollen in S1.2 und S1.3 erweitert. 24 Stunden Sitzung, zehn Minuten Bearer, fünf Sitzungen je Konto und maximal 32 aktive Bearer je Sitzung sind in S1.3 umgesetzt. |
| Gastansichten, Datumsfilter, Paging, Kategoriewerte und Trefffelder | S1.4 übernimmt den REST-Entwurf. Begonnene Treffen bleiben per ID lesbar und ein zusätzliches Datum muss bei `today=true` dem Berliner Kalendertag entsprechen. |
| Statuscodes bei Wiederholungen und privater Lesepfad für die eigene Teilnahme | S1.6. |
| Technische Integration der bestehenden Zusatzfilter und Demo-Ansichten, CSP für den Kartenbestand und IANA-Zeitbibliothek im Browser | S1.7. |
| Konkrete Produktversion, Verantwortlichkeit für Freigabe und Nachweisablage | S1.8. Öffentliche Freigabe erst nach Erfüllung der S5-Betriebsvoraussetzungen. |
