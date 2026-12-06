const assert = require('node:assert/strict');
const { launchBrowser } = require('./browser.cjs');
const { origin, routeFrontend, signedIn } = require('./frontend-fixture.cjs');

async function main() {
  const browser = await launchBrowser();
  try {
    const context = await browser.newContext({ timezoneId: 'Pacific/Honolulu', viewport: { width: 375, height: 850 } });
    const requests = [];
    const submissions = [];
    await routeFrontend(context, (url, request) => {
      if (url.pathname === '/api/auth/session/restore') return signedIn;
      if (url.pathname === '/api/meetups' && request.method() === 'POST') {
        submissions.push(request.postDataJSON());
        return { status: 503, json: { code: 'SERVICE_UNAVAILABLE' } };
      }
      if (url.pathname !== '/api/meetups') return;
      requests.push(Object.fromEntries(url.searchParams));
      const next = url.searchParams.has('cursor');
      return { json: { items: [{
        id: next ? '00000000-0000-0000-0000-000000000002' : '00000000-0000-0000-0000-000000000001',
        title: next ? 'Lerntreffen' : 'Basketballrunde', kind: next ? 'study' : 'sport',
        category: next ? 'Bibliotheken' : 'Basketballplätze', startsAt: next ? '2099-12-01T22:30:00Z' : '2080-10-27T01:30:00Z',
        place: { name: 'Testort', district: 'Rheinau' }, maxParticipants: 4, availablePlaces: next ? 0 : 3
      }], nextCursor: next ? null : 'synthetic-cursor' } };
    });
    const page = await context.newPage();
    await page.goto(origin + '/#/aktivitaeten');
    await page.getByRole('heading', { name: 'Basketballrunde' }).waitFor();
    assert.match(await page.locator('[data-when]').innerText(), /02:30/);
    await page.getByRole('button', { name: 'Weitere Aktivitäten laden' }).click();
    await page.getByRole('heading', { name: 'Lerntreffen' }).waitFor();
    assert.equal(requests.at(-1).cursor, 'synthetic-cursor');
    assert.equal(await page.locator('.activity-card').count(), 2);
    await page.locator('[data-filter=activity-spots]').check();
    assert.equal(await page.locator('.activity-card').count(), 1);
    await page.locator('[data-filter=activity-query]').fill('kein Treffer');
    await page.getByText('Keine passenden Aktivitäten.', { exact: true }).waitFor();
    await page.locator('[data-filter=activity-query]').fill('');
    await page.locator('[data-action=activity-quick][data-mode=week]').click();
    await page.getByText('Keine passenden Aktivitäten auf den geladenen Seiten.').waitFor();
    await page.locator('[data-filter=activity-district]').selectOption('Rheinau');
    await page.waitForFunction(() => !list.loading);
    assert.equal(requests.at(-1).district, 'Rheinau');
    assert.equal(requests.at(-1).cursor, undefined);

    await page.locator('.primary-cta').click();
    const form = page.locator('#activityForm');
    const field = name => form.locator(`[name=${name}]`);
    const button = form.locator('[type=submit]');
    const selected = await field('placeId').locator('option').nth(1).getAttribute('value');
    await field('placeId').selectOption(selected);
    await field('title').fill('Zeitumstellungsprobe');
    await field('meetingPoint').fill('Am Eingang');
    await field('date').fill('28.03.2027');
    await field('time').fill('02:30');
    await button.click();
    await form.getByText(/Diese Uhrzeit gibt es/).waitFor();
    assert.equal(submissions.length,0);
    await field('date').fill('31.10.2027');
    await field('endTime').fill('02:30');
    await field('startOffset').waitFor();
    await field('endOffset').waitFor();
    assert.equal(await field('startOffset').inputValue(), '');
    assert.equal(await field('endOffset').inputValue(), '');
    await field('startOffset').selectOption('2027-10-31T00:30:00.000Z');
    await field('endOffset').selectOption('2027-10-31T01:30:00.000Z');
    await button.click();
    await form.getByText(/vorübergehend nicht verfügbar/).waitFor();
    assert.equal(submissions[0].startsAt,'2027-10-31T00:30:00.000Z');
    assert.equal(submissions[0].endsAt,'2027-10-31T01:30:00.000Z');
    await field('startOffset').selectOption('2027-10-31T01:30:00.000Z');
    await field('endOffset').selectOption('2027-10-31T00:30:00.000Z');
    await button.click();
    await form.getByText(/Ende muss nach dem Beginn/).waitFor();
    assert.equal(submissions.length,1);
    page.once('dialog', dialog => dialog.accept());
    await page.keyboard.press('Escape');
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    console.log('Frontend-Funktionen bestanden. Cursor, Filter, Berliner Darstellung, Frühjahrslücke und explizite Herbstwahl.');

    const loginPage = await context.newPage();
    let restores = 0;
    await loginPage.route('**/api/auth/session/restore', route => {
      restores++;
      return route.fulfill(restores === 1
        ? { status: 401, json: { code: 'AUTH_INVALID_COOKIE' } }
        : signedIn);
    });
    await loginPage.route('**/api/auth/login', route => route.abort());
    await loginPage.goto(origin + '/#/profil');
    await loginPage.getByRole('button', { name: 'Anmelden', exact: true }).click();
    const loginForm = loginPage.locator('#loginForm');
    await loginForm.locator('[name=email]').fill('browser-login@stud.th-mannheim.de');
    await loginForm.locator('[name=password]').fill('synthetisches testpasswort');
    await loginForm.getByRole('button', { name: 'Anmelden', exact: true }).click();
    await loginForm.getByText('Der Server ist nicht erreichbar. Bitte versuche es erneut.').waitFor();
    assert.equal(restores, 1, 'Ein fehlgeschlagener Login übernimmt keine andere Cookie-Sitzung');
  } finally { await browser.close(); }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
