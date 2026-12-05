# Funktionale Anforderungen – StadtConnect Mannheim

**Mindset:** *Körper und Kopf* – Studierende in Mannheim finden spontan Leute für Sport und Lernen an realen, kostenlosen Orten in ihrem Viertel. Ohne Buchung, ohne Vereinsmitgliedschaft.

Akteure: **Gast** (nicht angemeldet), **Studierende:r** (angemeldet, ab 18), **Host** (Studierende:r, der ein Treffen anlegt).
Format: `FR-xx: <Rolle> kann <Fähigkeit>, damit <Nutzen>.` Priorität: **M** = Muss (MVP), **S** = Soll, **K** = Kann.

## A. Treffen finden und mitmachen (Kernnutzen)
- **FR-01 (M):** Ein Gast kann kommende Treffen (Sport/Lernen) als Liste sehen, damit er ohne Konto sieht, was los ist.
- **FR-02 (M):** Ein Gast kann Treffen nach Kategorie, Stadtbezirk und Datum filtern; ein Schnellfilter „Heute“ zeigt nur heutige Treffen.
- **FR-03 (M):** Ein Gast kann die Details eines Treffens sehen (Ort, Zeit, Treffpunkt, freie Plätze, Host, Niveau bzw. Lernthema).
- **FR-04 (M):** Ein:e Studierende:r kann einem Treffen beitreten, solange Plätze frei sind.
- **FR-05 (M):** Ein:e Studierende:r kann die Teilnahme zurückziehen; der Platz wird wieder frei.
- **FR-06 (S):** Ein:e Studierende:r kann sich bei vollem Treffen auf eine Warteliste setzen und rückt automatisch nach, wenn ein Platz frei wird.

## B. Treffen organisieren (Host)
- **FR-07 (M):** Ein:e Studierende:r kann ein Treffen mit Art (Sport/Lernen), Titel, Ort aus dem Ortskatalog, Datum, Uhrzeit, Treffpunkt und maximaler Teilnehmerzahl anlegen.
- **FR-08 (S):** Ein Host kann eine Mindestteilnehmerzahl festlegen; das Treffen zeigt „findet statt“ erst, wenn sie erreicht ist.
- **FR-09 (S):** Ein Host kann ein eigenes zukünftiges Treffen bearbeiten.
- **FR-10 (S):** Ein Host kann ein eigenes Treffen absagen; Teilnehmende sehen die Absage in „Meine Treffen“.
- **FR-11 (S):** Ein:e Studierende:r kann einen Link zu einem Treffen teilen (z. B. in WhatsApp), der ohne Konto die Details öffnet.
- **FR-12 (K):** Ein:e Studierende:r kann ein Treffen als Kalenderdatei (.ics) exportieren.
- **FR-13 (S):** Ein:e Studierende:r sieht unter „Meine Treffen“ eigene und beigetretene Treffen getrennt.

## C. Orte entdecken
- **FR-14 (M):** Das System stellt einen Katalog geprüfter realer Sport- und Lernorte (Lindenhof, Neckarau, Rheinau) bereit, aus dem Treffen einen Ort wählen.
- **FR-15 (S):** Ein Gast kann Orte auf einer Karte sehen und nach Kategorie und Stadtbezirk filtern.
- **FR-16 (S):** Ein Gast kann Ortsdetails mit Adresse, Zugang, Ausstattung und geplanten Treffen sehen; unbelegte Angaben erscheinen als „nicht bekannt“.
- **FR-17 (K):** Das System aktualisiert den Ortskatalog periodisch serverseitig aus OpenStreetMap (Overpass) und speichert Quelle und Abrufdatum je Ort.

## D. Konto und Profil
- **FR-18 (M):** Eine Person kann sich mit Name, Hochschul-E-Mail, Geburtsdatum und Passwort registrieren; Registrierung nur ab 18.
- **FR-19 (M):** Ein:e Studierende:r kann sich an- und abmelden (Bearer-Token).
- **FR-20 (S):** Ein:e Studierende:r kann das Profil bearbeiten (Stadtbezirk, Studiengang, Interessen) und je Feld die öffentliche Sichtbarkeit festlegen; E-Mail und Geburtsdatum sind nie öffentlich.
- **FR-21 (K):** Das System bestätigt die Hochschul-E-Mail per Link, damit nur Studierende teilnehmen.

## E. Gemeinschaft und Sicherheit
- **FR-22 (K):** Ein:e Studierende:r kann eine Gruppe mit wiederkehrenden Treffen anlegen, ihr beitreten und sie verlassen.
- **FR-23 (S):** Ein:e Studierende:r kann ein Treffen mit Begründung melden.
- **FR-24 (K):** Teilnehmende eines Treffens können kurze Nachrichten an alle Teilnehmenden schreiben.

## KI-Prüfung: Redundanzen, Widersprüche, Lücken
Geprüft mit KI gegen den Prototyp (README, `app.js`), das Feedback der Dozierenden und vergleichbare Angebote (Meetup, Spontacts, Hochschulsport Uni Mannheim).
- **Redundanzen entfernt:** „Demo-Anmeldung“ und „Profil wechseln“ des Prototyps sind Demo-Artefakte und gehen in FR-19 auf. Getrennte Chat-Anforderungen für Treffen und Gruppen sind zu FR-24 zusammengelegt.
- **Widersprüche aufgelöst:** (1) Prototyp-Registrierung ohne Passwort gegenüber der geforderten Bearer-Auth → FR-18/FR-19 mit Passwort. (2) „Nur Studierende“ gegenüber unverifizierter Selbstauskunft → FR-21 (Hochschul-E-Mail). (3) Overpass-Abruf im Browser ist durch Rate-Limits der öffentlichen Instanzen unzuverlässig → FR-17 serverseitig und periodisch.
- **Lücken ergänzt:** Organisationsfunktionen, die Vergleichsangebote schwach abdecken: Mindestteilnehmerzahl (FR-08), Warteliste (FR-06), Teilen-Link (FR-11), Kalenderexport (FR-12), „Heute“-Filter (FR-02).
- **Bewusst herabgestuft:** Chat (FR-24, K), weil Studierende ohnehin Messenger nutzen; der Teilen-Link deckt den Bedarf günstiger ab.
- **Offen:** Moderation gemeldeter Inhalte (wer bearbeitet Meldungen?), Benachrichtigungen, Barrierefreiheit der Orte. Annahmen sind nicht durch Nutzerbefragung belegt.
