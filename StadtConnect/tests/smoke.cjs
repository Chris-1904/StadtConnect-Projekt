const assert = require('node:assert/strict');
const { launchBrowser } = require('./browser.cjs');
const { origin, routeFrontend, signedIn } = require('./frontend-fixture.cjs');

const id = '00000000-0000-0000-0000-000000000001';
const path = '/api/meetups/' + id;

async function main() {
  const browser = await launchBrowser();
  try {
    let restorations = 0;
    let joins = 0;
    let logoutFailed = true;
    let logoutSucceeded = false;
    const context = await browser.newContext();
    await routeFrontend(context, (url, request) => {
      if (url.pathname === '/api/auth/session/restore') {
        restorations++;
        if (restorations === 1) return { status: 429, headers: { 'Retry-After': '60' }, json: { code: 'RATE_LIMITED' } };
        if (logoutSucceeded) return { status: 401, json: { code: 'SESSION_NOT_RESTORABLE' } };
        return { json: { ...signedIn.json, accessToken: 'synthetic-bearer-' + restorations } };
      }
      if (url.pathname === path) return { json: {
        id, title: 'Synthetisches Testtreffen', kind: 'sport', category: 'Basketballplätze',
        place: { id: 'test', name: 'Testort', district: 'Lindenhof' }, startsAt: '2099-12-01T22:30:00Z',
        endsAt: null, meetingPoint: 'Am Eingang', host: { displayName: 'Testhost' },
        description: null, level: 'all', topic: null, maxParticipants: 4, availablePlaces: joins===2?2:3
      } };
      if (url.pathname === path + '/participants/me') return { json: {
        meetupId: id, status: joins===2?'confirmed':'none', joinedAt: null
      } };
      if (url.pathname === path + '/participants') {
        assert.equal(request.method(),'POST');
        joins++;
        if(joins===1)return { status: 401, json: { code: 'AUTH_INVALID_TOKEN' } };
        assert.equal(request.headers().authorization, 'Bearer synthetic-bearer-3');
        return { status: 201, json: { meetupId: id, status: 'confirmed', joinedAt: '2027-01-01T00:00:00Z' } };
      }
      if (url.pathname === '/api/auth/logout') {
        if(logoutFailed)return { status: 503, json: { code: 'SERVICE_UNAVAILABLE' } };
        logoutSucceeded = true;
        return { status: 204 };
      }
    });
    const page = await context.newPage();
    await page.goto(origin+'/#/aktivitaeten/'+id);
    await page.getByText('Zu viele Anfragen. Versuche es in 60 Sekunden erneut.').waitFor();
    assert.equal(await page.getByRole('button',{name:'Teilnehmen',exact:true}).count(),0);
    await page.getByRole('button',{name:'Erneut versuchen'}).click();
    const join=page.getByRole('button',{name:'Teilnehmen',exact:true});
    await join.click();
    await page.locator('.toast').filter({hasText:'Die Sitzung wurde wiederhergestellt. Bitte löse die Aktion erneut aus.'}).waitFor();
    await join.waitFor();
    assert.equal(joins,1,'Abgewiesener Schreibrequest wird nicht automatisch wiederholt');
    await join.click();
    await page.getByText('Deine Teilnahme ist bestätigt.').waitFor();
    await page.locator('.nav').getByRole('button',{name:'Mein Profil'}).click();
    await page.getByRole('button',{name:'Abmelden',exact:true}).click();
    await page.locator('.toast').filter({hasText:/Abmeldung nicht bestätigt/}).waitFor();
    logoutFailed=false;
    await page.getByRole('button',{name:'Abmelden',exact:true}).click();
    await page.getByRole('button',{name:'Anmelden',exact:true}).waitFor();
    await page.reload();
    await page.getByRole('button',{name:'Anmelden',exact:true}).waitFor();
    console.log('Frontend-Smoke bestanden. Quoten, einmaliger Restore, bewusstes Wiederholen und unbestätigter Logout.');
  } finally { await browser.close(); }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
