const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const { launchBrowser } = require('./browser.cjs');
const { items } = require('../data/catalog.json');

const [origin, command, ...prefix] = process.argv.slice(2);
const password = 'Synthetic UI test passphrase';
const pixel = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=', 'base64');
const action = (page, name) => page.locator(`[data-action="${name}"]`).first();
const navigate = (page, name) => page.locator('.nav').getByRole('button', { name, exact: true }).click();
const fill = (page, form, name, value) => page.locator(`#${form} [name="${name}"]`).fill(value);
const submit = (page, form) => page.locator(`#${form} [type=submit]`).click();
const response = (page, path, method = 'GET') => page.waitForResponse(r =>
  new URL(r.url()).pathname === path && r.request().method() === method);
const checkText = (page, text) => page.getByText(text, { exact: true }).first().waitFor();
const compose = (...args) => execFileSync(command, [...prefix, ...args], { stdio: 'ignore' });

async function login(page, email) {
  await fill(page, 'loginForm', 'email', email);
  await fill(page, 'loginForm', 'password', password);
  const pending = response(page, '/api/auth/login', 'POST');
  await submit(page, 'loginForm');
  const loginResponse = await pending;
  assert.equal(loginResponse.status(), 200);
  await page.locator('#loginForm').waitFor({ state: 'detached' });
  assert.equal(loginResponse.headers()['cache-control'], 'no-store');
  const data = await loginResponse.json();
  assert.equal(Date.parse(data.sessionExpiresAt) - Date.parse(data.accessTokenExpiresAt), 85800000);
  return data;
}

async function registerAndLogin(page, displayName, email) {
  await navigate(page, 'Mein Profil');
  await action(page, 'register').click();
  await fill(page, 'registerForm', 'displayName', displayName);
  await fill(page, 'registerForm', 'email', email);
  await fill(page, 'registerForm', 'birthDate', '2000-02-29');
  await fill(page, 'registerForm', 'password', password);
  const pending = response(page, '/api/auth/register', 'POST');
  await submit(page, 'registerForm');
  assert.equal((await pending).status(), 201);
  return login(page, email);
}

async function main() {
  const browser = await launchBrowser();
  const errors = [];
  async function context(viewport = { width: 1440, height: 900 }) {
    const ctx = await browser.newContext({ viewport, timezoneId: 'Pacific/Honolulu', reducedMotion: 'reduce' });
    await ctx.route('https://basemaps.cartocdn.com/**', route => route.fulfill({ contentType: 'image/png', body: pixel }));
    await ctx.addInitScript(() => {
      globalThis.cspViolations = [];
      document.addEventListener('securitypolicyviolation', event => globalThis.cspViolations.push(event.violatedDirective));
    });
    ctx.on('page', page => {
      page.setDefaultTimeout(10000);
      page.on('pageerror', error => errors.push(error.message));
    });
    return ctx;
  }
  async function checkPrivacy(page, session) {
    const safe = await page.evaluate(({ accessToken, password }) => {
      const storage = JSON.stringify([Object.entries(localStorage), Object.entries(sessionStorage)]);
      return [storage, location.href, document.cookie, document.documentElement.innerHTML].every(value =>
        !value.includes(accessToken) && !value.includes(password) && !value.includes('stadtconnect_dev_restore'));
    }, { accessToken: session.accessToken, password });
    assert.ok(safe, 'Anmeldedaten bleiben aus DOM, Cookie-JavaScript, URL und Web Storage');
    const cookie = (await page.context().cookies()).find(value => value.name === 'stadtconnect_dev_restore');
    assert.ok(cookie?.httpOnly && cookie.sameSite === 'Strict' && cookie.path === '/');
  }

  try {
    const guest = await (await context({ width: 375, height: 850 })).newPage();
    await guest.addInitScript(() => localStorage.setItem('stadtconnect_students_v3',
      JSON.stringify({ activeUserId: 'demo', users: [{ id: 'demo', name: 'Fiktives Altkonto' }] })));
    const document = await guest.goto(origin);
    assert.match(document.headers()['content-security-policy'], /script-src 'self'/);
    assert.equal(document.headers()['referrer-policy'], 'no-referrer');
    const buildVersion = await guest.locator('meta[name=stadtconnect-version]').getAttribute('content');
    assert.match(buildVersion, /^\d+\.\d+\.\d+$/);
    assert.equal(buildVersion, process.env.STADTCONNECT_RELEASE_VERSION || buildVersion);
    assert.equal(await guest.locator('#productVersion').innerText(), 'Version ' + buildVersion);
    await guest.locator('.leaflet-tile-loaded').first().waitFor();
    await guest.locator('[data-action=mobile-mode][data-mode=list]').click();
    await guest.locator('.place-row').first().waitFor();
    assert.deepEqual((await guest.locator('.place-row').evaluateAll(rows => rows.map(row => row.dataset.placeCard))).sort(),
      items.map(item => item.id).sort());
    assert.ok(await guest.evaluate(() => markerIndex.size === 25 && document.documentElement.scrollWidth <= innerWidth));
    const activityNav = guest.locator('.nav').getByRole('button', { name: 'Aktivitäten', exact: true });
    await activityNav.focus();
    await guest.keyboard.press('Enter');
    await checkText(guest, 'Keine passenden Aktivitäten.');
    await navigate(guest, 'Mein Profil');
    await action(guest, 'login').waitFor();
    assert.equal(await guest.getByText('Fiktives Altkonto').count(), 0);
    await navigate(guest, 'Gruppen');
    await checkText(guest, 'Gruppen stehen in einer späteren Ausbaustufe zur Verfügung.');
    console.log('OK Gast, Leerzustand, Altidentität isoliert, mobile Karte und 25 API-Orte');

    const hostContext = await context();
    const host = await hostContext.newPage();
    await host.goto(origin);
    const hostSession = await registerAndLogin(host, '<b>Synthetischer Host</b>', 'ui-host@stud.th-mannheim.de');
    await checkPrivacy(host, hostSession);
    const restored = response(host, '/api/auth/session/restore', 'POST');
    await host.reload();
    const restoreResponse = await restored;
    assert.equal(restoreResponse.status(), 200);
    const restoredData = await restoreResponse.json();
    assert.equal(restoredData.sessionExpiresAt, hostSession.sessionExpiresAt);
    assert.ok(restoredData.accessToken !== hostSession.accessToken, 'Restore liefert neuen Bearer');
    await checkText(host, '<b>Synthetischer Host</b>');

    const place = items.find(p => p.district === 'Rheinau' && p.categories.includes('Basketballplätze'));
    await host.goto(origin + '/#/entdecken/' + place.id);
    await host.locator('.place-primary-action').click();
    const form = host.locator('#activityForm');
    assert.equal(await form.locator('[name=placeId]').inputValue(), place.id);
    const date=await host.evaluate(() => berlinTime.addDays(berlinTime.day(),1));
    await fill(host, 'activityForm', 'title', '<img src=x onerror=alert(1)> Testtreffen');
    await fill(host, 'activityForm', 'date', date);
    await fill(host, 'activityForm', 'time', '18:30');
    await fill(host, 'activityForm', 'meetingPoint', 'Am Eingang');
    await fill(host, 'activityForm', 'maxParticipants', '2');
    const created = response(host, '/api/meetups', 'POST');
    await submit(host, 'activityForm');
    const creation = await created;
    assert.equal(creation.status(), 201);
    const { id } = await creation.json();
    const detailUrl = origin + '/#/aktivitaeten/' + id;
    const participationPath = '/api/meetups/' + id + '/participants';
    await checkText(host, 'Du organisierst dieses Treffen.');
    await checkText(host, '1/2 Teilnehmende');
    console.log('OK Registrierung TH, Login, 24-Stunden-Frist, Reload, Ortswahl und Anlage');

    await guest.goto(origin + '/#/aktivitaeten');
    const filters = [
      ['category','Basketballplätze','category'],
      ['district','Rheinau','district'],
      ['date',date,'date']
    ];
    for (const [field, value, param] of filters) {
      const pending = guest.waitForResponse(r => {
        const url = new URL(r.url());
        return url.pathname === '/api/meetups' && url.searchParams.get(param) === value;
      });
      const control = guest.locator(`[data-filter=activity-${field}]`);
      if (field==='date') await control.fill(value);
      else await control.selectOption(value);
      assert.equal(new URL((await pending).url()).searchParams.get(param), value);
    }
    await guest.locator('.activity-card').first().waitFor();
    assert.equal(await guest.locator('.activity-card').count(), 1);
    const today = guest.waitForResponse(r => new URL(r.url()).searchParams.get('today') === 'true');
    await guest.locator('[data-action=activity-quick][data-mode=today]').click();
    const todayParams = new URL((await today).url()).searchParams;
    assert.equal(todayParams.get('today'), 'true');
    assert.equal(todayParams.has('date'), false);
    await checkText(guest,'Heute gibt es keine passenden Aktivitäten.');
    await guest.goto(detailUrl);
    await checkText(guest, '<img src=x onerror=alert(1)> Testtreffen');
    await checkText(guest, 'Zur Teilnahme anmelden');
    assert.equal(await guest.locator('img[src=x]').count(), 0);
    const publicDetail = await (await guest.request.get(origin + '/api/meetups/' + id)).json();
    assert.deepEqual(Object.keys(publicDetail.host), ['displayName']);
    assert.equal((await guest.request.get(origin + participationPath + '/me')).status(), 401);
    console.log('OK kombinierte Gastfilter, Heute, öffentlicher Direktaufruf und Schutz privater Felder');

    const participantContext = await context();
    const participant = await participantContext.newPage();
    await participant.goto(origin);
    const participantSession = await registerAndLogin(participant, 'Synthetische Teilnahme', 'ui-member@stud.hs-mannheim.de');
    await checkPrivacy(participant, participantSession);
    await participant.goto(detailUrl);
    const stale = await participantContext.newPage();
    await stale.goto(detailUrl);

    const other = await (await context()).newPage();
    await other.goto(origin);
    await registerAndLogin(other, 'Synthetisches drittes Konto', 'ui-other@stud.th-mannheim.de');
    await other.goto(detailUrl);
    await action(other,'join').waitFor();
    await action(stale,'join').waitFor();
    const join = response(participant, participationPath, 'POST');
    await action(participant,'join').click();
    const joined = await join;
    assert.equal(joined.status(), 201);
    assert.equal(await joined.request().headerValue('cookie'), null);
    await checkText(participant, 'Deine Teilnahme ist bestätigt.');
    await checkText(participant, '2/2 Teilnehmende');
    await checkText(participant, 'Ausgebucht');

    for (const [page, code, message] of [
      [stale,'ALREADY_JOINED','Du nimmst bereits an dieser Aktivität teil.'],
      [other,'MEETUP_FULL','Diese Aktivität ist ausgebucht.']
    ]) {
      const pending=response(page,participationPath,'POST');
      await action(page,'join').click();
      const conflict=await pending;
      assert.equal(conflict.status(),409);
      assert.equal((await conflict.json()).code,code);
      await checkText(page,message);
      await checkText(page,'2/2 Teilnehmende');
    }
    await participant.reload();
    await checkText(participant, 'Deine Teilnahme ist bestätigt.');
    const withdraw=response(participant,participationPath+'/me','DELETE');
    await action(participant,'withdraw').click();
    assert.equal((await withdraw).status(),204);
    await checkText(participant,'1/2 Teilnehmende');
    await action(participant,'join').waitFor();
    const independent = await (await context()).newPage();
    await independent.goto(origin + '/#/profil');
    await action(independent, 'login').click();
    const secondSession = await login(independent, 'ui-member@stud.hs-mannheim.de');
    assert.ok(secondSession.sessionId !== participantSession.sessionId, 'Separater Login erzeugt eine eigene Sitzung');
    await navigate(participant, 'Mein Profil');
    const loggedOut=response(participant,'/api/auth/logout','POST');
    await action(participant,'logout').click();
    assert.equal((await loggedOut).status(),204);
    const denied=response(participant,'/api/auth/session/restore','POST');
    await participant.reload();
    assert.equal((await denied).status(),401);
    await action(participant,'login').waitFor();
    await stale.reload();
    await checkText(stale,'Zur Teilnahme anmelden');
    assert.equal((await participant.request.post(origin + participationPath, {
      headers: { Authorization: 'Bearer ' + participantSession.accessToken }
    })).status(), 401);
    await independent.reload();
    await checkText(independent, 'Synthetische Teilnahme');
    await independent.goto(detailUrl);
    await action(independent,'join').waitFor();
    const rejoin = response(independent, participationPath, 'POST');
    await action(independent,'join').click();
    assert.equal((await rejoin).status(), 201);
    await checkText(independent, '2/2 Teilnehmende');
    console.log('OK Registrierung HS, getrennte Konten, Platzkonflikte, Reload, Rückzug und Logout mit unabhängiger Sitzung');

    compose('exec','-T','postgres','sh','-c',
      'PGPASSWORD="$POSTGRES_PASSWORD" psql --no-password -h postgres -U "$POSTGRES_USER" -d "$POSTGRES_DB" -v ON_ERROR_STOP=1 -c "UPDATE sessions SET created_at=now()-interval \'25 hours\', expires_at=now()-interval \'1 hour\'"');
    await other.reload();
    await checkText(other, 'Zur Teilnahme anmelden');
    assert.equal(await action(other,'join').count(),0);
    compose('pause','postgres');
    try{
      const unavailable=response(guest,'/api/places');
      await guest.goto(origin+'/?db-test=1#/entdecken');
      await guest.locator('[data-action=mobile-mode][data-mode=list]').click();
      assert.equal((await unavailable).status(),503);
      await checkText(guest,'Ortsdaten nicht erreichbar');
      assert.equal(await guest.locator('.place-row').count(),0);
      await navigate(guest,'Mein Profil');
      await checkText(guest,'Der Dienst ist vorübergehend nicht verfügbar. Bitte versuche es erneut.');
    }finally{compose('unpause','postgres')}
    const recovered=response(guest,'/api/auth/session/restore','POST');
    await action(guest,'retry-session').click();
    assert.equal((await recovered).status(),401);
    await action(guest,'login').waitFor();
    await guest.goto(origin+'/#/entdecken');
    await guest.locator('[data-action=mobile-mode][data-mode=list]').click();
    await guest.locator('.place-row').first().waitFor();
    assert.equal(await guest.locator('.place-row').count(),25);
    for(const page of [guest,host,participant,stale,other,independent]) assert.deepEqual(await page.evaluate(()=>cspViolations),[]);
    assert.deepEqual(errors,[]);
    console.log('OK realer Sitzungsablauf, pausierte Datenbank, Wiederanlauf und CSP');
  } finally { await browser.close(); }
}

main().catch(error => { console.error(error.stack || error.message); process.exitCode = 1; });
