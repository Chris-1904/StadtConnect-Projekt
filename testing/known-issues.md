# Bekannte Fehler

## FR-12 · Kalenderexport

Der bestehende Demo-Export maskiert Semikolons in iCalendar-Textwerten fehlerhaft. Im Titel `Basketball, 3; gegen 3` erhält das Komma einen Backslash, das Semikolon bleibt unverändert. Damit verletzt die Ausgabe die Vorgabe für iCalendar-Textwerte. Der vorhandene Browserfall F3 in `StadtConnect/tests/features.cjs` prüft Download, Datumswerte, Zeilenformat und weitere Bestandteile. Sein JavaScript-Vergleich für das Semikolon verliert den Backslash ebenfalls, weshalb F3 trotz des Fehlers grün ist. [RFC 5545, Abschnitt 3.3.11](https://www.rfc-editor.org/rfc/rfc5545#section-3.3.11)

Der Befund lässt sich mit der vorhandenen Funktion `icsText` reproduzieren. Dieser gezielte Vergleich endet derzeit mit Status 1:

```sh
node <<'JS'
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('StadtConnect/app.js', 'utf8');
const icsText = source.split(/\r?\n/).find(line => line.startsWith('function icsText('));
const actual = vm.runInNewContext(icsText + '\nicsText("Basketball, 3; gegen 3")');
const expected = String.raw`Basketball\, 3\; gegen 3`;
console.log({ actual, expected });
process.exitCode = Number(actual !== expected);
JS
```

Der serverseitige Kalenderexport und eine Regression mit korrekt maskierten Textwerten gehören zu S4. Der lokale Pflichtlauf behält die bestehenden Browserprüfungen bei.

## FR-17 · Externer Overpass-Dienst

Öffentliche Overpass-Instanzen haben im Prototyp Anfragen unter anderem mit 406 und 429 abgewiesen. Die dokumentierte Live-Prüfung erhielt von `overpass.private.coffee` auch HTTP 200 mit `text/html` anstelle eines OSM-JSON-Dokuments. Der Prototyp zeigt den lokalen geprüften Bestand weiter. Die Browser-Suite simuliert Fehler und prüft Bestandserhalt sowie das Verhalten bei `Retry-After`. Die optionale Live-Prüfung misst die momentane Erreichbarkeit. [Frontend-Testhistorie](../StadtConnect/README.md#tests-und-wartung) · [Geodaten-Prüfbericht](../StadtConnect/GEODATEN-PRUEFBERICHT.md)

Der Live-Lauf in Phase 0.6 bestätigte diesen Fehler mit HTTP 200, `text/html` und null Elementen. CARTO und die zehn Live-Browser-Prüfungen waren erfolgreich. Der kombinierte Live-Lauf endete mit Status 1.

Der periodische serverseitige Import ist für S6 vorgesehen. Die Tests dafür brauchen kontrollierte Fälle für Zeitlimits, Rate Limits, ungültige Antworten, bestandserhaltende Fehlerbehandlung und Herkunftsdaten. Die Einsatzbereitschaft des Imports wird separat von der Erreichbarkeit öffentlicher Server bewertet.
