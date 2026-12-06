const { launchBrowser } = require('./browser.cjs');
const { createRunDirectory } = require('./test-output.cjs');
const output = createRunDirectory('place-details');
const fs=require('node:fs/promises'),path=require('node:path'),assert=require('node:assert/strict'),catalog=require('../data/catalog.json');
const { origin, routeFrontend, signedIn } = require('./frontend-fixture.cjs');
const checks=[],errors=[];
const check=(name,value)=>{assert.ok(value,name);checks.push(name);console.log('OK',name)};
(async()=>{const b=await launchBrowser();let externalInfoRequests=0;
 try{const context=await b.newContext({viewport:{width:1440,height:1000},reducedMotion:'reduce',timezoneId:'Europe/Berlin'});await routeFrontend(context,url=>url.pathname==='/api/auth/session/restore'?signedIn:undefined,()=>externalInfoRequests++);
  const page=await context.newPage();page.on('pageerror',e=>errors.push(e.message));await page.goto(origin);await page.locator('.place-row').first().waitFor();await page.waitForFunction(()=>api.account());
  const forbidden=/Position & Datenquelle|Innenpunkt|Originalquelle öffnen|Freizeitflächenkataster|Objekt ma_|\b49\.\d{4,}|geografische Prüfung/i;
  for(const place of catalog.items){await page.evaluate(id=>navigate('Entdecken',id),place.id);const text=await page.locator('.place-detail').innerText();check(`${place.name}: übersichtliche vollständige Ortsdetails`,await page.locator('.place-fact').count()===4&&text.includes('Standort')&&text.includes('Öffnungszeiten')&&text.includes('Realer Ort')&&!forbidden.test(text));}
  check('Öffnen aller Ortsdetails löst keine externen Informationsabfragen aus',externalInfoRequests===0);
  const sport=catalog.items.find(p=>p.name.trim()==='48-er Platz');await page.evaluate(id=>navigate('Entdecken',id),sport.id);
  check('48-er Platz: Almenhof statt fehlender Standortangabe',(await page.locator('#place-location').locator('..').innerText()).includes('Almenhof, Mannheim'));
  check('Sportplatz ohne Stundenbeleg zeigt Nicht bekannt',await page.locator('#place-hours').locator('..').innerText().then(t=>t.includes('Nicht bekannt')));
  check('Keine aus einer Sportkategorie erfundenen Körbe oder Tore',!/(Basketballkörbe|\d+ Körbe|Vorhandene Tore)/.test(await page.locator('.place-detail').innerText()));
  const boxes=await page.locator('.place-fact').evaluateAll(nodes=>nodes.map(n=>{const r=n.getBoundingClientRect();return {x:r.x,y:r.y}}));check('Desktop: Informationsbereich zweispaltig',boxes[1].x>boxes[0].x+200&&Math.abs(boxes[0].y-boxes[1].y)<2);
  check('Geplante Treffen am Ort sind als spätere Funktion gekennzeichnet',await page.locator('.place-activities').innerText().then(text=>text.includes('späteren Ausbaustufe')));
  await page.screenshot({path:path.join(output,'screenshots/ortsdetails-sport-desktop.png'),fullPage:true});
  await page.locator('.place-primary-action').click();check('Sportaktion wählt Sporttreffen und richtigen Ort',await page.locator('#activityForm [name=type]').inputValue()==='Sporttreffen'&&await page.locator('#activityForm [name=placeId]').inputValue()===sport.id);await page.keyboard.press('Escape');
  await page.locator('[data-action=show-place-map]').click();await page.locator('.leaflet-popup').waitFor();check('Auf Karte anzeigen öffnet bestehenden Marker mit Hervorhebung',await page.locator('.osm-pin.selected').count()===1&&await page.evaluate(id=>ui.selectedPlace===id,sport.id));
  await page.evaluate(()=>navigate('Entdecken','ma_library_rheinau'));
  check('Bibliothek zeigt bestätigte Zeiten und Lernplätze',await page.locator('.place-detail').innerText().then(t=>t.includes('13:00–19:00')&&t.includes('Lese- und Lernplätze')&&t.includes('WLAN')));
  check('Bibliothek verwendet passende Bezeichnungen und keine Sportwarnung',await page.locator('.place-primary-action').innerText()==='Hier Lerntreffen erstellen'&&!/Sportarten|Sportfläche|Hier Sporttreffen|reserviert keinen Arbeitsplatz/.test(await page.locator('.place-detail').innerText()));
  await page.screenshot({path:path.join(output,'screenshots/ortsdetails-bibliothek-desktop.png'),fullPage:true});
  await page.locator('.place-primary-action').click();check('Lernaktion wählt richtigen Ort und bewahrt Reservierungshinweis im Formular',await page.locator('#activityForm [name=type]').inputValue()==='Lerntreffen'&&await page.locator('#activityForm [name=placeId]').inputValue()==='ma_library_rheinau'&&(await page.locator('#activityForm').innerText()).includes('Die Teilnahme reserviert keine Fläche und keinen Raum.'));await page.keyboard.press('Escape');
  check('Website der Bibliothek vorhanden, Originalquellen-Button entfernt',await page.locator('.place-website a').count()===1&&await page.getByRole('link',{name:'Originalquelle öffnen',exact:true}).count()===0);
  await page.locator('.data-credits summary').click();check('Erforderliche Quellen und Lizenz weiterhin zugänglich',(await page.locator('.data-credits').innerText()).includes('Stadt Mannheim (2026)')&&await page.locator('.data-credits a[href="https://www.govdata.de/dl-de/by-2-0"]').count()===1);await page.locator('.data-credits summary').click();
  for(const width of [320,375,430,768,1440]){await page.setViewportSize({width,height:900});for(const id of [sport.id,'ma_library_neckarau','ma_library_rheinau']){await page.evaluate(id=>navigate('Entdecken',id),id);check(`${id}: kein Überlauf bei ${width}px`,await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1));}if(width<=430){const rects=await page.locator('.place-fact').evaluateAll(nodes=>nodes.map(n=>n.getBoundingClientRect().x));check(`Informationsbereich einspaltig bei ${width}px`,rects.every(x=>Math.abs(x-rects[0])<2))}}
  await page.setViewportSize({width:375,height:900});await page.evaluate(id=>navigate('Entdecken',id),sport.id);await page.screenshot({path:path.join(output,'screenshots/ortsdetails-sport-mobil.png'),fullPage:true});await page.evaluate(()=>navigate('Entdecken','ma_library_neckarau'));await page.screenshot({path:path.join(output,'screenshots/ortsdetails-bibliothek-mobil.png'),fullPage:true});
  await page.locator('.place-primary-action').focus();await page.keyboard.press('Shift+Tab');await page.keyboard.press('Tab');check('Hauptaktion hat sichtbaren Tastaturfokus',await page.locator('.place-primary-action').evaluate(el=>el===document.activeElement&&getComputedStyle(el).outlineStyle!=='none'));await page.keyboard.press('Enter');check('Hauptaktion per Tastatur bedienbar',await page.locator('#activityForm').count()===1);await page.keyboard.press('Escape');
  check('Bestehende Hauptnavigation unverändert vorhanden',await page.locator('.nav button').count()===5&&await page.locator('.primary-cta').count()===1);
  check('Keine JavaScript-Laufzeitfehler in Ortsdetails',errors.length===0);await fs.writeFile(path.join(output,'place-details-result.json'),JSON.stringify({date:new Date().toISOString(),passed:checks.length,checks,errors,mode:'Echte lokale Ortsdaten und bestätigte Stunden; Kartenkacheln im Funktionstest simuliert'},null,2));console.log('Bestanden:',checks.length);
 }finally{await b.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
