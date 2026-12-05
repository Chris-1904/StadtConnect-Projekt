# StadtConnect Mannheim

Buildfreier lokaler Web-Prototyp für studentische Sport- und Lerntreffen ab 18 Jahren. Die bestehende Anwendung wurde direkt im vorhandenen Ordner weiterentwickelt. Design und Hauptnavigation bleiben erhalten.

## Start

- Windows: `start-server.bat` doppelklicken (Python 3 erforderlich).
- macOS/Linux: `sh start-server.sh` im Projektordner (Python 3 erforderlich).
- Browser: **http://localhost:8000**.
- Alternativ: `python -m http.server 8000 --bind 127.0.0.1`.

Alle Anwendungsskripte, Bibliotheken, Bezirksgrenzen und der Ortsbestand liegen lokal. Internet wird für echte CARTO-Kartenbilder und die optionale OSM-Aktualisierung benötigt. Zum Ansehen kann auch `index.html` geöffnet werden; für konsistente Browser-Speicherung den lokalen Server verwenden. `localhost`, `127.0.0.1` und `file:` haben möglicherweise getrennte Speicher.

## Geografisches Gebiet und Orte

Unterstützt werden ausschließlich die vollständigen offiziellen Stadtbezirke **Lindenhof, Neckarau und Rheinau**. Almenhof und Niederfeld gehören zu Neckarau und sind keine eigenen Filteroptionen mehr. Die Zuordnung verwendet amtliche Polygone mit Innenringen, keine Rechteck-/Radiusprüfung und keine Schätzung anhand von Bezirksnamen.

Der lokale Bestand enthält **25 geografisch geprüfte reale Quellorte**: Lindenhof 7, Neckarau 10, Rheinau 8. Quelle sind amtliche Mannheimer Sport-/Freizeitflächen und offizielle Bibliotheksseiten. Er ist kein vollständiges Verzeichnis und keine Vor-Ort-Zugangsprüfung. Fehlende Kategorien werden nicht mit erfundenen Orten aufgefüllt.

- [Quellen, Lizenz, Kategorienzahlen und Aktualisierung](data/QUELLEN.md)
- [Vollständiges Ortsinventar](data/ORTE.md)
- [Aktueller geografischer Prüfbericht](GEODATEN-PRUEFBERICHT.md)
- [Ortsdetails, Informationsquellen und aktuelle Tests](ORTSDETAILS-PRUEFBERICHT.md)

Entdecken bietet Suche, kombinierbare Kategorien-/Bezirksfilter, scrollbare Ortsliste, synchronisierte Marker, Clustering und optional sichtbare Bezirksgrenzen. Der Ausschnitt wird aus den tatsächlichen Grenzen berechnet. Mobil lassen sich Filter aufklappen und Karte/Liste umschalten. Die Ortsdetails zeigen kompakt Standort, belegte Öffnungszeiten, Zugang sowie Sportarten oder Lernplätze und Ausstattung. „Auf Karte anzeigen“ hebt den vorhandenen Marker hervor. Technische Ortsnachweise bleiben intern; „Quellen & Lizenzen“ im Seitenfuß hält die Herkunft zugänglich.

## Datenversorgung

Beim Start und Filtern erfolgt keine externe Ortsabfrage. „OSM aktualisieren“ fragt einen konfigurierten Anbieter einmal mit einer Sammelabfrage und Originalgeometrie/-metadaten an. Bei Fehlern bleibt der lokale Bestand erhalten; mindestens 60 Sekunden Wartezeit, längeres zugängliches `Retry-After` wird berücksichtigt. Keine Endpunktwechsel oder automatischen Wiederholungsschleifen.

Aktuelle OSM-Daten konnten hier wegen HTTP 406/429, Timeout und HTTP 502 nicht zuverlässig bezogen werden. Deshalb ist der ausgelieferte lokale Bestand ausdrücklich ein amtlicher Ersatzbestand; es wird keine aktuelle OSM-Vollständigkeit behauptet. Reale CARTO-Kartenbilder wurden erfolgreich geprüft.

### Öffnungszeiten und Ausstattung automatisch aktualisieren

**2 von 25 Orten haben bestätigte Öffnungszeiten:** die Bibliothekszweigstellen Neckarau und Rheinau. Die veröffentlichten Wochenzeiten und eindeutig belegte Ausstattung werden automatisch aus den offiziellen Seiten gelesen, über Einrichtungsname und bestehende Standortkoordinate zugeordnet und lokal gespeichert. Bei den 23 Sportorten sind keine verlässlichen Öffnungszeiten belegt. Nutzungs-/Mietzeiten werden nicht dafür verwendet.

Kontrollierte Aktualisierung mit vorhandenem Node.js und Python 3:

```text
node scripts/update-place-info.mjs
```

Der Befehl lädt die bereits bekannten offiziellen Ortsseiten, wertet sie aus und baut den lokalen Katalog neu. Bei einem HTTP-Fehler bleibt der ausgelieferte Katalog erhalten. Änderungen an Seitenstruktur oder Einrichtungsidentität werden in `data/place-info.json` unter `problems` gemeldet; unklare Zeiten werden nicht bestätigt. Optional lässt sich der Python-Pfad über `STADTCONNECT_PYTHON` angeben. Auch der vollständige Import `scripts/update-geodata.mjs` aktualisiert diese Informationen.

Bei einem erfolgreichen optionalen OSM-Import wird `opening_hours` automatisch ausgewertet. Unterstützt sind einfache Wochenzeiten, geschlossene Tage, `PH off` und ausdrücklich belegtes `24/7`. Komplexe Sonderregeln bleiben unbekannt; abweichende auswertbare Quellen werden als „Angaben ungeklärt“ angezeigt. Es gibt keine Berechnung „jetzt geöffnet“ und keine zusätzliche API mit Schlüssel. Das Öffnen von Ortsdetails fragt keine externen Informationen ab.

## Aktivitäten, Gruppen, Chats und Profile

Die bisherigen Abläufe bleiben erhalten: Treffen erstellen/bearbeiten/absagen, beitreten/zurückziehen; Gruppen erstellen/beitreten/verlassen; lokale Chats mit Teilnahme-/Mitgliedschaftsprüfung; Profilbearbeitung, Sichtbarkeit, Demo-Profilwechsel und Registrierung ab 18 ohne Passwort. Profilwechsel unter „Mein Profil → Profil wechseln“ erlaubt Vorführungen mit Max, Mia, Jonas und Lea.

Neue und bearbeitete Aktivitäten können nur gültige reale Orte aus den drei Bezirken auswählen. Fiktive Demoaktivitäten tragen eine sichtbare Kennzeichnung. Sie sind keine tatsächlich angekündigten Veranstaltungen. Eine Teilnahme reserviert weder eine Sportfläche noch einen Bibliotheksplatz oder Gruppenraum.

## Bestehende Daten und Migration

Der vorhandene Local-Storage-Schlüssel `stadtconnect_students_v3` bleibt erhalten. Alte Bezirkspräferenzen Almenhof/Niederfeld werden Neckarau zugeordnet. Unzulässige Orte, fiktive Standorte sowie alte OSM-Mittelpunkte ohne Originalgeometrie und Objektmetadaten werden nicht wieder als Ergebnisse oder Auswahl angeboten. Ausgeschlossene gespeicherte Orte bleiben unter `quarantinedPlaces`, Originalstände unter `stadtconnect_recovery_v3` bzw. Schlüsseln mit Zeitstempel erhalten.

Nutzeraktivitäten ohne gültigen Ort bleiben erhalten, werden aber nicht mehr als aktuelle Angebote angezeigt. Ihre Hosts können im Profil die Details öffnen und einen gültigen Ort neu zuordnen. Es erfolgt keine heimliche Verlegung zu einer beliebigen Anlage. Ältere v1-Daten bleiben zusätzlich im bisherigen Legacy-Archiv erhalten.

„Mein Profil → Demo-Sicherung“ exportiert aktuellen Stand und vorhandene Sicherungen. Eine Importoberfläche ist nicht implementiert. Zurücksetzen verlangt eine Bestätigung und erhält Sicherungen. Browserbereinigung kann lokale Daten löschen; gleichzeitige Änderungen mehrerer Tabs werden nicht zusammengeführt.

## Real und simuliert

**Reale Daten:** amtliche Bezirks-/Objektgeometrien, offizielle Bibliotheks-Standortpunkte, automatisch ausgelesene Bibliothekszeiten und belegte Ausstattung sowie CARTO-/OSM-Kartenbilder. Die aktuelle öffentliche Nutzbarkeit, Vor-Ort-Sperrungen, einzelne Gerätepositionen und Vollständigkeit sind nicht unabhängig bestätigt.

**Lokale Simulation:** Konten/Anmeldung, Studierendenstatus, Treffen, Teilnehmerplätze, Gruppen, Chats und Meldungen. Kein Backend, keine Kommunikation zwischen Geräten, keine Moderation oder Reservierung. Es wird kein Passwort angefordert. Hochschule ist eine Selbstauskunft.

## Tests und Wartung

Die Tests benötigen Node.js ab Version 20 mit npm sowie Python 3. Für Python sind keine zusätzlichen Pakete erforderlich. Die Befehle beginnen im Repository-Stamm.

```sh
cd StadtConnect
npm ci
npm test
```

Playwright wird über `npm ci` lokal in der Version aus `package-lock.json` installiert. Unter Linux suchen die Browser-Tests nach `chromium` oder `chromium-browser` im `PATH`. Unter Kali Linux wurde dafür `/usr/bin/chromium` verwendet. Ohne gefundenes System-Chromium verwenden die Tests das von Playwright verwaltete Chromium. Der folgende Befehl installiert dieses Chromium lokal.

```sh
npm run browser:install
```

Mit `STADTCONNECT_CHROME` kann ein anderer Browser ausdrücklich gewählt werden. Dazu die Variable auf den vollständigen Pfad einer Chrome- oder Chromium-Programmdatei setzen. `STADTCONNECT_PYTHON` wählt bei Bedarf den Python-Interpreter. Ohne Vorgabe verwendet der Testlauf `python3` unter Linux/macOS sowie `py -3` oder `python` unter Windows.

| Befehl | Umfang |
| --- | --- |
| `npm test` | Node-, Python- und Browser-Prüfungen mit lokalen Daten und simulierten Diensten |
| `npm run test:node` | Syntax von `app.js`, Geometrie, Quellen und Ortsinformationen |
| `npm run test:python` | HTML-Extraktion der Bibliotheksinformationen |
| `npm run test:browser` | Geografie und Migration, Smoke/Responsive, Ortsdetails und Komfortfunktionen |
| `npm run test:compose -- http://127.0.0.1:8000` | Browser-Smoke-Test gegen einen bereits gestarteten Compose-Stack mit 25 Ortsdatensätzen |
| `npm run test:live` | Browser mit echten CARTO-Kacheln und Diagnose der öffentlichen Overpass- und CARTO-Dienste |
| `npm run test:all` | Führt die Testgruppen aus `npm test` und `npm run test:live` aus |

Die lokalen Browser-Skripte laden die Projektdateien über Playwright und kommen ohne separaten Webserver aus. Für den Compose-Smoke-Test startet `make e2e-tests` einen eigenen Stack. Der npm-Testlauf führt nach einem fehlgeschlagenen Testprogramm die übrigen Programme aus und meldet anschließend einen Fehlerstatus. Neue Protokolle, JSON-Berichte und Screenshots liegen in separaten, von Git ignorierten Laufverzeichnissen unter `tests/artifacts/`. Die lokalen Testskripte erzeugen auch bei Einzelaufrufen eigene Ausgabeverzeichnisse für ihre Dateien. Die eingecheckten Berichte unter `tests/` und Bilder unter `tests/screenshots/` dokumentieren frühere Läufe.

### Verifizierter Lauf unter Kali Linux am 5. Dezember 2026

Alle 327 lokalen Prüfungen und 10 Browser-Prüfungen mit echten CARTO-Kacheln bestanden. Der Browser lud 42 echte Kartenkacheln. Bei den zwei externen Dienstprüfungen bestand CARTO. `overpass.private.coffee` antwortete mit HTTP 200 und dem Inhaltstyp `text/html`. Die Antwort enthielt kein auswertbares JSON mit OSM-Elementen. Deshalb meldete `npm run test:all` insgesamt 338 bestandene und eine fehlgeschlagene Prüfung und endete mit Status 1. Der gleiche Overpass-Fehler trat in beiden vollständigen Läufen auf.

`scripts/update-geodata.mjs` und die Quellenhinweise dokumentieren den optionalen Datenimport. Proj4js dient nur dem Wartungsimport, wird nicht im Browser geladen und liegt mit Lizenz unter `scripts/vendor/`.

Relative Assets, Touchbedienung, dynamische Kartengröße und Safe-Area-Abstände bleiben für eine spätere Capacitor-Integration vorbereitet. In ein späteres Webverzeichnis gehören `index.html`, `styles.css`, `app.js`, `geo.js`, `place-info.js`, `place-data.js`, `data/catalog.js`, `data/QUELLEN.md` und `assets/`; keine Recherchedaten oder Test-/Wartungsskripte. Native Projekte wurden nicht angelegt oder auf Android/iOS getestet.
