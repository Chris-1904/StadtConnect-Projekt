/* Browser-Prüfungen für die Komfort-Features (F1, F3, F4, F5, F7, Q1, Q2, Q3).
   Lädt die echten Projektdateien über eine Test-URL; Kartenbilder sind künstlich, externe Abrufe gesperrt. */
const { launchBrowser } = require('./browser.cjs');
const assert=require('node:assert/strict');
const fs=require('node:fs/promises');
const path=require('node:path');
const root=path.resolve(__dirname,'..');
const origin='http://stadtconnect.test';
const png=Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=','base64');
const only=(process.env.ONLY||'').split(',').filter(Boolean);
const results=[],errors=[];
const check=(name,value)=>{assert.ok(value,name);results.push(name);console.log('OK',name)};
async function setup(context){
  await context.route('**/*',async route=>{
    const url=new URL(route.request().url());
    if(url.hostname==='stadtconnect.test'){
      const rel=decodeURIComponent(url.pathname==='/'?'index.html':url.pathname.slice(1));const file=path.resolve(root,rel);
      if(!file.startsWith(root+path.sep))return route.fulfill({status:403,body:''});
      try{const body=await fs.readFile(file);const type={'.html':'text/html','.js':'text/javascript','.css':'text/css','.png':'image/png','.svg':'image/svg+xml'}[path.extname(file)]||'application/octet-stream';return route.fulfill({body,contentType:type})}catch{return route.fulfill({status:404,body:''})}
    }
    if(url.hostname.endsWith('cartocdn.com'))return route.fulfill({contentType:'image/png',body:png});
    return route.abort();
  });
}
async function fresh(browser,fixedTime){
  const context=await browser.newContext({viewport:{width:1280,height:900},acceptDownloads:true,timezoneId:'Europe/Berlin',locale:'de-DE'});await setup(context);
  const page=await context.newPage();page.on('pageerror',e=>errors.push(String(e)));
  if(fixedTime)await page.clock.setFixedTime(fixedTime);
  await page.goto(origin+'/');await page.waitForSelector('.nav');return {context,page};
}
const nav=(page,name)=>page.locator('.nav').getByRole('button',{name,exact:true}).click();
const cards=page=>page.locator('#activityResults .activity-card').count();
async function editDB(page,fn,arg){await page.evaluate(([src,arg])=>{const k='stadtconnect_students_v3';const db=JSON.parse(localStorage.getItem(k));new Function('db','arg',src)(db,arg);localStorage.setItem(k,JSON.stringify(db))},[fn,arg]);await page.reload();await page.waitForSelector('.nav')}
const tests={
async F1(browser){const today='2026-11-24';const {context,page}=await fresh(browser,new Date(today+'T11:00:00Z'));
  await nav(page,'Aktivitäten');const all=await cards(page);check('F1: Ausgangsliste hat Treffen',all>=4);
  await page.locator('[data-action="activity-quick"][data-mode="today"]').click();
  check('F1: Heute-Knopf ist gedrückt',await page.locator('[data-mode="today"]').getAttribute('aria-pressed')==='true');
  check('F1: Ohne heutige Treffen erscheint Leerzustand mit Erstellen-Knopf',await page.getByText('Heute ist noch nichts geplant').isVisible()&&await page.locator('#activityResults [data-action="new-activity"]').isVisible());
  await editDB(page,"db.activities.find(a=>a.id==='a4').date=arg;db.activities.find(a=>a.id==='a4').time='23:59';db.activities.find(a=>a.id==='a4').endTime=''",today);
  await nav(page,'Aktivitäten');
  if(await page.locator('[data-mode="today"]').getAttribute('aria-pressed')!=='true')await page.locator('[data-mode="today"]').click();
  check('F1: Heute zeigt genau das heutige Treffen',await cards(page)===1&&await page.locator('#activityResults').getByText('Tischtennis nach der Vorlesung').isVisible());
  await page.locator('[data-mode="week"]').click();
  check('F1: Diese Woche schließt Heute aus und zeigt alle Treffen der nächsten 7 Tage',await page.locator('[data-mode="today"]').getAttribute('aria-pressed')==='false'&&await cards(page)===4);
  await page.locator('[data-filter="activity-date"]').fill('2026-11-27');
  check('F1: Datumsfeld hebt Schnellfilter auf',await page.locator('[data-mode="week"]').getAttribute('aria-pressed')==='false');
  await page.locator('[data-mode="week"]').click();
  check('F1: Schnellfilter leert das Datumsfeld',await page.locator('[data-filter="activity-date"]').inputValue()==='');
  await page.locator('.activity-filter-card [data-action="reset-activity-filters"]').click();
  check('F1: Zurücksetzen hebt Schnellfilter auf',await page.locator('[aria-pressed="true"]').count()===0&&await cards(page)===4);
  await context.close()},
async F3(browser){const {context,page}=await fresh(browser);
  await editDB(page,"const a=db.activities.find(a=>a.id==='a1');a.title='Basketball, 3; gegen 3';a.description='Lockere Runde.\\nAnfänger willkommen – wir spielen bis es dunkel wird und danach gibt es noch ein kühles Getränk am Wasserturm.'");
  const open=id=>page.evaluate(id=>performAction('details-activity',{id}),id);
  await open('a1');check('F3: Kein Kalenderknopf ohne Teilnahme',await page.locator('[data-action="calendar-export"]').count()===0);
  await page.locator('[data-action="toggle-activity"]').click();
  check('F3: Nach Beitritt erscheint „In Kalender“',await page.locator('[data-action="calendar-export"]').isVisible());
  const [dl]=await Promise.all([page.waitForEvent('download'),page.locator('[data-action="calendar-export"]').click()]);
  const text=await fs.readFile(await dl.path(),'utf8');
  check('F3: Dateiname endet auf .ics',/^stadtconnect-basketball-3-gegen-3\.ics$/.test(dl.suggestedFilename()));
  check('F3: Gültiger Rahmen mit CRLF',text.startsWith('BEGIN:VCALENDAR\r\nVERSION:2.0\r\n')&&text.endsWith('END:VCALENDAR\r\n')&&!/[^\r]\n/.test(text));
  const unfolded=text.replace(/\r\n /g,'');
  const a1=await page.evaluate(()=>{const a=activityById('a1');return {start:new Date(`${a.date}T${a.time}`).toISOString(),end:new Date(`${a.date}T${a.endTime}`).toISOString()}});
  const stamp=s=>s.replace(/[-:]/g,'').replace(/\.\d{3}/,'');
  check('F3: Beginn und Ende in UTC korrekt',unfolded.includes(`DTSTART:${stamp(a1.start)}`)&&unfolded.includes(`DTEND:${stamp(a1.end)}`));
  check('F3: Sonderzeichen escaped',unfolded.includes('SUMMARY:Basketball\\, 3\; gegen 3'));
  check('F3: Zeilenumbruch in Beschreibung als \\n',unfolded.includes('Lockere Runde.\\nAnfänger'));
  check('F3: Ort mit Name und Mannheim, GEO vorhanden',/LOCATION:[^\r]*Mannheim/.test(unfolded)&&/GEO:49\.\d+;8\.\d+/.test(unfolded));
  check('F3: Keine Zeile länger als 75 Byte',text.split('\r\n').every(l=>Buffer.byteLength(l)<=75));
  await page.evaluate(()=>{activityById('a1').status='cancelled';render()});
  check('F3: Abgesagtes Treffen ohne Kalenderknopf',await page.locator('[data-action="calendar-export"]').count()===0);
  await context.close()},
async F5(browser){const {context,page}=await fresh(browser);
  await nav(page,'Aktivitäten');
  check('F5: Bestehende Treffen ohne Mindestzahl zeigen keinen Status und keine Migrationsmeldung',await page.locator('[data-quorum]').count()===0&&await page.locator('main .notice.info').count()===0);
  await page.locator('.top-actions [data-action="new-activity"]').click();
  const f=n=>page.locator(`#activityForm [name="${n}"]`);
  await f('title').fill('Mindestzahl-Test');await f('description').fill('Drei gegen drei.');
  await f('placeId').selectOption({index:1});await f('meetingPoint').fill('Am Eingang');await f('max').fill('6');await f('minParticipants').fill('7');
  await page.locator('#activityForm button[type="submit"]').click();
  check('F5: Mindestzahl über Maximum wird abgelehnt',await page.locator('[data-error="minParticipants"]').isVisible()&&await page.evaluate(()=>!db.activities.some(a=>a.title==='Mindestzahl-Test')));
  await f('minParticipants').fill('3');await page.locator('#activityForm button[type="submit"]').click();
  const a=await page.evaluate(()=>db.activities.find(a=>a.title==='Mindestzahl-Test'));
  check('F5: Mindestzahl wird gespeichert',a&&a.minParticipants===3);
  check('F5: Detail zeigt „Noch 2 Personen fehlen“',await page.getByText('Findet statt ab 3 Personen · Noch 2 Personen fehlen').isVisible());
  await nav(page,'Aktivitäten');
  check('F5: Karte zeigt Status',await page.locator('.activity-card',{hasText:'Mindestzahl-Test'}).locator('[data-quorum]').innerText()==='Noch 2 Personen fehlen');
  await editDB(page,"db.activities.find(a=>a.id===arg).attendees.push('mia','lea')",a.id);await nav(page,'Aktivitäten');
  check('F5: Bei erreichter Mindestzahl „Findet statt“',await page.locator('.activity-card',{hasText:'Mindestzahl-Test'}).locator('[data-quorum]').innerText()==='Findet statt');
  await editDB(page,"db.activities.find(a=>a.id===arg).attendees=['max','mia']",a.id);await nav(page,'Aktivitäten');
  check('F5: Einzahl „Noch 1 Person fehlt“',await page.locator('.activity-card',{hasText:'Mindestzahl-Test'}).locator('[data-quorum]').innerText()==='Noch 1 Person fehlt');
  await page.evaluate(id=>{performAction('edit-activity',{id});return new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))},a.id);await f('minParticipants').fill('');await page.locator('#activityForm button[type="submit"]').click();await page.locator('#activityForm').waitFor({state:'detached'});
  check('F5: Feld leeren entfernt die Mindestzahl',await page.evaluate(id=>activityById(id).minParticipants===null,a.id)&&await page.locator('[data-quorum]').count()===0);
  await context.close()},
async F7(browser){const {context,page}=await fresh(browser);
  await context.addInitScript(()=>{window.__copied=null;Object.defineProperty(navigator,'clipboard',{value:{writeText:async t=>{window.__copied=t}},configurable:true})});await page.reload();await page.waitForSelector('.nav');
  check('F7: Startseite hat Adresse #/entdecken',new URL(page.url()).hash==='#/entdecken');
  await nav(page,'Aktivitäten');check('F7: Seitenwechsel schreibt #/aktivitaeten',new URL(page.url()).hash==='#/aktivitaeten');
  await page.locator('.activity-card',{hasText:'Basketball nach der Vorlesung'}).locator('[data-action="details-activity"]').click();
  check('F7: Treffen hat eigene Adresse',new URL(page.url()).hash==='#/aktivitaeten/a1');
  await page.reload();await page.waitForSelector('.nav');
  check('F7: Neuladen bleibt auf dem Treffen',await page.locator('h1',{hasText:'Basketball nach der Vorlesung'}).isVisible());
  await page.goBack();await page.waitForFunction(()=>location.hash==='#/aktivitaeten');
  check('F7: Browser-Zurück führt zur Liste',await page.evaluate(()=>ui.page==='Aktivitäten'&&ui.detail===null)&&await page.locator('#activityResults').isVisible());
  await page.goForward();await page.waitForFunction(()=>ui.detail==='a1');check('F7: Browser-Vor führt wieder zum Treffen',true);
  await page.locator('[data-action="copy-link"]').click();await page.waitForTimeout(200);
  check('F7: „Link kopieren“ legt die Adresse in die Zwischenablage',await page.evaluate(()=>window.__copied)===origin+'/#/aktivitaeten/a1');
  check('F7: Hinweis auf lokale Speicherung beim Treffen-Link',(await page.locator('.toast').innerText()).includes('nur in diesem Browser'));
  const p2=await context.newPage();await p2.goto(origin+'/#/gruppen/g1');await p2.waitForSelector('.nav');
  check('F7: Direktaufruf einer Gruppe',await p2.locator('h1',{hasText:'Basketball nach der Vorlesung'}).isVisible()&&await p2.evaluate(()=>ui.page==='Gruppen'));
  const pid=await p2.evaluate(()=>realPlaces[0].id),pname=await p2.evaluate(()=>realPlaces[0].name);
  await p2.goto(origin+'/#/entdecken/'+encodeURIComponent(pid));await p2.waitForFunction(id=>ui.detail===id,pid);
  check('F7: Direktaufruf eines Ortes (Sonderzeichen in ID)',await p2.locator('h1',{hasText:pname}).isVisible());
  await p2.goto(origin+'/#/aktivitaeten/gibtesnicht');await p2.waitForFunction(()=>ui.detail==='gibtesnicht');
  check('F7: Unbekannte ID zeigt „nicht gefunden“',await p2.getByText('Dieses Treffen existiert nicht mehr.').isVisible());
  const p3=await context.newPage();await p3.goto(origin+'/#unsinn');await p3.waitForSelector('.nav');
  check('F7: Ungültige Adresse fällt auf Entdecken zurück',await p3.evaluate(()=>ui.page==='Entdecken'&&location.hash==='#/entdecken'));
  await context.close()},
async Q1(browser){const {context,page}=await fresh(browser);
  await nav(page,'Aktivitäten');
  await page.locator('[data-filter="activity-district"]').selectOption('Neckarau');
  await page.locator('[data-filter="activity-category"]').selectOption('Basketballplätze');
  await page.locator('[data-filter="activity-spots"]').check();
  await page.locator('#activitySearch').fill('Vorlesung');
  await page.locator('[data-mode="week"]').click();
  const n=await cards(page);
  await page.reload();await page.waitForSelector('.nav');await nav(page,'Aktivitäten');
  check('Q1: Bezirk, Kategorie, freie Plätze und Suche bleiben nach Neuladen',await page.locator('[data-filter="activity-district"]').inputValue()==='Neckarau'&&await page.locator('[data-filter="activity-category"]').inputValue()==='Basketballplätze'&&await page.locator('[data-filter="activity-spots"]').isChecked()&&await page.locator('#activitySearch').inputValue()==='Vorlesung');
  check('Q1: Schnellfilter bleibt und Ergebnis ist gleich',await page.locator('[data-mode="week"]').getAttribute('aria-pressed')==='true'&&await cards(page)===n);
  check('Q1: Eigener Speicherschlüssel, Demodaten unberührt',await page.evaluate(()=>!!localStorage.getItem('stadtconnect_activity_filters_v1')&&!('activityQuery' in JSON.parse(localStorage.getItem('stadtconnect_students_v3')))));
  await page.locator('.activity-filter-card [data-action="reset-activity-filters"]').click();
  await page.reload();await page.waitForSelector('.nav');await nav(page,'Aktivitäten');
  check('Q1: Zurücksetzen löscht den gespeicherten Stand',await page.evaluate(()=>localStorage.getItem('stadtconnect_activity_filters_v1')===null)&&await page.locator('[data-filter="activity-district"]').inputValue()==='Alle drei Stadtbezirke'&&await page.locator('[aria-pressed="true"]').count()===0);
  await page.evaluate(()=>localStorage.setItem('stadtconnect_activity_filters_v1',JSON.stringify({date:'2020-01-01',district:'Ludwigshafen',category:'<script>',spots:'ja'})));
  await page.reload();await page.waitForSelector('.nav');await nav(page,'Aktivitäten');
  check('Q1: Vergangenes Datum und ungültige Werte werden verworfen',await page.locator('[data-filter="activity-date"]').inputValue()===''&&await page.locator('[data-filter="activity-district"]').inputValue()==='Alle drei Stadtbezirke'&&!await page.locator('[data-filter="activity-spots"]').isChecked()&&await cards(page)>=4);
  await nav(page,'Entdecken');await page.waitForSelector('[data-place-card]');
  const total=await page.locator('[data-place-card]').count();
  await page.locator('[data-filter="place-district"]').selectOption('Neckarau');
  await page.locator('[data-action="toggle-category"][data-category="Basketballplätze"]').click();
  await page.locator('#placeSearch').fill('Platz');
  await page.locator('[data-filter="district-outlines"]').uncheck();
  const mapCount=await page.locator('[data-place-card]').count(),mapIds=await page.evaluate(()=>filteredPlaces().map(p=>p.id).join());
  await page.reload();await page.waitForSelector('[data-place-card]');
  check('Q1: Kartenfilter (Bezirk, Kategorie, Suche) bleiben nach Neuladen',await page.locator('[data-filter="place-district"]').inputValue()==='Neckarau'&&await page.locator('#placeSearch').inputValue()==='Platz'&&await page.evaluate(()=>ui.selectedCats.has('Basketballplätze')&&ui.selectedCats.size===1));
  check('Q1: Karte zeigt nach Neuladen dieselben Orte',mapCount<total&&await page.locator('[data-place-card]').count()===mapCount&&await page.evaluate(()=>filteredPlaces().map(p=>p.id).join())===mapIds);
  check('Q1: Bezirksgrenzen-Einstellung bleibt',!await page.locator('[data-filter="district-outlines"]').isChecked());
  await page.locator('[data-action="reset-place-filters"]').first().click();await page.reload();await page.waitForSelector('[data-place-card]');
  check('Q1: Zurücksetzen der Kartenfilter bleibt nach Neuladen',await page.locator('[data-place-card]').count()===total&&await page.locator('[data-filter="place-district"]').inputValue()==='Alle drei Stadtbezirke');
  await page.evaluate(()=>localStorage.setItem('stadtconnect_map_filters_v1',JSON.stringify({district:'Mannheim-Mitte',categories:['Erfunden','Skateparks'],query:5})));
  await page.reload();await page.waitForSelector('[data-place-card]');
  check('Q1: Ungültige Kartenfilter werden verworfen, gültige übernommen',await page.locator('[data-filter="place-district"]').inputValue()==='Alle drei Stadtbezirke'&&await page.evaluate(()=>[...ui.selectedCats].join()==='Skateparks'&&ui.placeQuery===''));
  await page.evaluate(()=>localStorage.setItem('stadtconnect_map_filters_v1','{kaputt'));
  await page.evaluate(()=>localStorage.setItem('stadtconnect_activity_filters_v1','{kaputt'));await page.reload();await page.waitForSelector('.nav');
  check('Q1: Beschädigter Eintrag bricht die App nicht',await page.locator('.nav').isVisible());
  await context.close()},
async Q2(browser){const {context,page}=await fresh(browser);
  const r=await page.evaluate(()=>{const at=(d,t='10:00')=>new Date(`${d}T${t}:00`);return {
    heute:relativeDay('2026-11-22',at('2026-11-22','23:59')),morgen:relativeDay('2026-11-23',at('2026-11-22','23:59')),
    monat:relativeDay('2026-12-01',at('2026-11-30')),jahr:relativeDay('2027-01-01',at('2026-12-31')),
    dst:relativeDay('2026-10-26',at('2026-10-24')),drei:relativeDay('2026-11-25',at('2026-11-22')),sechs:relativeDay('2026-11-28',at('2026-11-22')),
    sieben:relativeDay('2026-11-29',at('2026-11-22')),gestern:relativeDay('2026-11-21',at('2026-11-22')),kaputt:relativeDay('x',at('2026-11-22'))}});
  check('Q2: Heute/Morgen über Mitternacht',r.heute==='Heute'&&r.morgen==='Morgen');
  check('Q2: Monats- und Jahreswechsel',r.monat==='Morgen'&&r.jahr==='Morgen');
  check('Q2: Zeitumstellung (25.10.) ändert die Tageszählung nicht',r.dst==='Übermorgen');
  check('Q2: In 3 bis 6 Tagen, danach volles Datum',r.drei==='In 3 Tagen'&&r.sechs==='In 6 Tagen'&&r.sieben===''&&r.gestern===''&&r.kaputt==='');
  const run=await page.evaluate(()=>{const o={status:'active',date:'2026-11-22',time:'17:00',endTime:'18:30'};const t=x=>new Date(`2026-11-22T${x}:00`);return [isRunning(o,t('16:59')),isRunning(o,t('17:30')),isRunning(o,t('18:30')),isRunning({...o,endTime:''},t('17:59')),whenShort(o,t('17:30'))]});
  check('Q2: „Läuft gerade“ zwischen Beginn und Ende (ohne Ende: 1 Stunde)',!run[0]&&run[1]&&!run[2]&&run[3]&&run[4].startsWith('Läuft gerade'));
  await nav(page,'Aktivitäten');
  const t=await page.locator('.activity-card',{hasText:'Basketball nach der Vorlesung'}).locator('[data-when]').innerText();
  check('Q2: Karte zeigt „Übermorgen, 17:00 Uhr“ für das Treffen in 2 Tagen',t.trim()==='Übermorgen, 17:00 Uhr');
  await page.evaluate(()=>performAction('details-activity',{id:'a1'}));
  const d=await page.locator('[data-when]').innerText();
  check('Q2: Detail zeigt relativen Tag und volles Datum mit Ende',/^Übermorgen · .+, \d\d\. .+17:00 – 18:30 Uhr$/.test(d.trim()));
  await context.close()},
async Q3(browser){const {context,page}=await fresh(browser);const dialogs=[];
  const answer=accept=>page.once('dialog',d=>{dialogs.push(d.message());accept?d.accept():d.dismiss()});
  const openNew=()=>page.locator('.top-actions [data-action="new-activity"]').click();
  const open=()=>page.locator('.modal-backdrop').count();
  await openNew();await page.locator('[data-action="close-modal"]').first().click();
  check('Q3: Unverändertes Formular schließt ohne Rückfrage',await open()===0&&dialogs.length===0);
  await openNew();await page.locator('#activityForm [name="title"]').fill('Halb fertig');answer(false);await page.keyboard.press('Escape');
  check('Q3: Esc mit Änderungen fragt nach',dialogs.length===1&&dialogs[0].startsWith('Änderungen verwerfen?'));
  check('Q3: „Abbrechen“ im Dialog behält Formular und Eingabe',await open()===1&&await page.locator('#activityForm [name="title"]').inputValue()==='Halb fertig');
  answer(false);await page.locator('.modal-backdrop').click({position:{x:5,y:5}});
  check('Q3: Klick neben das Formular fragt ebenfalls nach',dialogs.length===2&&await open()===1);
  answer(true);await page.locator('#activityForm [data-action="close-modal"]').click();
  check('Q3: Bestätigen verwirft und schließt',dialogs.length===3&&await open()===0);
  await openNew();await page.locator('#activityForm [name="type"]').selectOption('Lerntreffen');answer(true);await page.keyboard.press('Escape');
  check('Q3: Auch Auswahlfelder zählen als Änderung',dialogs.length===4&&await open()===0);
  await openNew();const desc=page.locator('#activityForm [name="description"]');
  check('Q3: Zeichenzähler startet bei 0 / 800',await page.locator('#activityForm .char-count').first().innerText()==='0 / 800');
  await desc.fill('x'.repeat(730));
  check('Q3: Zeichenzähler aktualisiert und warnt nahe der Grenze',await page.locator('#activityForm .char-count').first().innerText()==='730 / 800'&&await page.locator('#activityForm .char-count.near-limit').count()===1);
  answer(true);await page.keyboard.press('Escape');
  await page.evaluate(()=>performAction('details-activity',{id:'a1'}));await page.locator('[data-action="toggle-activity"]').click();
  await page.evaluate(()=>{db.activeUserId='mia';render()});await page.evaluate(()=>performAction('edit-activity',{id:'a1'}));
  await page.locator('#activityForm [name="title"]').fill('Gespeichert ohne Rückfrage');const before=dialogs.length;
  await page.locator('#activityForm button[type="submit"]').click();
  check('Q3: Nach dem Speichern keine Rückfrage',dialogs.length===before&&await open()===0&&await page.evaluate(()=>activityById('a1').title)==='Gespeichert ohne Rückfrage');
  await nav(page,'Mein Profil');await page.locator('[data-action="edit-profile"]').click();
  check('Q3: Zähler auch im Profil (Kurzbeschreibung 300)',(await page.locator('#profileForm .char-count').innerText()).endsWith('/ 300'));
  await page.locator('#profileForm [name="vis_gender"]').check();answer(false);await page.keyboard.press('Escape');
  check('Q3: Häkchen im Profil zählen als Änderung',dialogs.length===before+1&&await open()===1);
  answer(true);await page.keyboard.press('Escape');
  await page.locator('[data-action="login"]').first().click();await page.keyboard.press('Escape');
  check('Q3: Auswahlfenster ohne Formular (Profilwechsel) schließt ohne Rückfrage',dialogs.length===before+2&&await open()===0);
  await context.close()},
};
(async()=>{
  const browser=await launchBrowser();
  try{for(const [name,fn] of Object.entries(tests)){if(only.length&&!only.includes(name))continue;await fn(browser)}
    check('Features: keine JavaScript-Laufzeitfehler',errors.length===0||(console.error(errors),false));
    console.log(`Bestanden: ${results.length} Prüfungen`);
  }finally{await browser.close()}
})().catch(e=>{console.error('FEHLER',e.message);console.error(errors);process.exit(1)});
