const assert = require('node:assert/strict');
const { launchBrowser } = require('./browser.cjs');
const { items } = require('../data/catalog.json');

async function main() {
  const origin = new URL(process.argv[2]).origin;
  const browser = await launchBrowser();
  try {
    const now = new Date();
    const berlinToday = now.toLocaleDateString('sv-SE', { timeZone: 'Europe/Berlin' });
    const timezoneId = ['Pacific/Honolulu', 'Pacific/Kiritimati'].find(
      zone => now.toLocaleDateString('sv-SE', { timeZone: zone }) !== berlinToday,
    );
    assert.ok(timezoneId);
    const page = await browser.newPage({ viewport: { width: 1440, height: 1000 }, timezoneId });
    page.setDefaultTimeout(10_000);
    const errors = [];
    const tileKeys = [];
    page.on('pageerror', error => errors.push(error.message));

    await page.route('https://basemaps.cartocdn.com/**', route => {
      tileKeys.push(new URL(route.request().url()).searchParams.get('key'));
      return route.fulfill({
        contentType: 'image/png',
        body: Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=', 'base64'),
      });
    });

    const document = await page.goto(origin, { waitUntil: 'domcontentloaded' });
    assert.equal(document.status(), 200);
    await page.locator('.leaflet-container').waitFor();
    const places = page.locator('.place-row');
    await places.first().waitFor();
    assert.equal(await places.count(), 25);
    await page.waitForFunction(() => document.querySelector('.leaflet-tile-loaded'));
    assert.ok(tileKeys.length > 0 && tileKeys.every(key => key === 'synthetic-browser-key'));

    const firstPlace = places.first();
    const name = await firstPlace.locator('.place-name').innerText();
    await firstPlace.getByRole('button', { name: /Details/ }).click();
    const heading = page.locator('.place-detail h1');
    await heading.waitFor();
    assert.equal((await heading.innerText()).trim(), name);

    const api = await page.evaluate(async () => {
      const response = await fetch('/api/places', { signal: AbortSignal.timeout(10_000) });
      return { status: response.status, type: response.headers.get('content-type'), places: await response.json() };
    });
    assert.equal(api.status, 200);
    assert.match(api.type, /^application\/json\b/);
    assert.equal(api.places.length, 25);
    assert.ok(api.places.every(place => place.real === true));
    assert.deepEqual(api.places.map(place => place.id).sort(), items.map(place => place.id).sort());
    const csrf = await page.evaluate(async () => {
      // Der Browser liefert Origin und Fetch Metadata. Der absichtlich fehlende
      // Intent-Header muss die synthetische Registrierung ohne Konto blockieren.
      const response = await fetch('/api/auth/register', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ displayName: 'Browserprobe', email: 'browser@stud.th-mannheim.de',
          birthDate: '2000-02-29', password: 'synthetic browser password' }),
      });
      return { status: response.status, cache: response.headers.get('cache-control'),
        body: await response.json() };
    });
    assert.equal(csrf.status, 403);
    assert.equal(csrf.cache, 'no-store');
    assert.equal(csrf.body.code, 'CSRF_REJECTED');
    const birthday = new Date(`${berlinToday}T00:00:00Z`);
    const berlinMonth = birthday.getUTCMonth();
    birthday.setUTCFullYear(birthday.getUTCFullYear() - 18);
    if (birthday.getUTCMonth() !== berlinMonth) birthday.setUTCDate(0);
    const adult = birthday.toISOString().slice(0, 10);
    birthday.setUTCDate(birthday.getUTCDate() + 1);
    const minor = birthday.toISOString().slice(0, 10);
    const age = await page.evaluate(async ({ adult, minor }) => {
      async function register(email, birthDate) {
        const response = await fetch('/api/auth/register', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json', 'X-StadtConnect-Intent': 'same-origin' },
          body: JSON.stringify({ displayName: 'Browserprobe', email, birthDate,
            password: 'synthetic browser password' }),
        });
        return { status: response.status, cache: response.headers.get('cache-control'),
          body: await response.json() };
      }

      return {
        younger: await register('browser-minor@stud.th-mannheim.de', minor),
        adult: await register('browser-adult@stud.th-mannheim.de', adult),
      };
    }, { adult, minor });
    assert.equal(age.younger.status, 400);
    assert.equal(age.younger.body.errors[0].code, 'MINIMUM_AGE_NOT_MET');
    assert.equal(age.adult.status, 201);
    assert.equal(age.adult.cache, 'no-store');
    assert.deepEqual(Object.keys(age.adult.body).sort(), ['createdAt', 'displayName', 'id']);
    assert.deepEqual(errors, []);
    console.log('Compose-Smoke-Test bestanden. Karte, 25 Orte, Ortsdetails und REST-Antwort, CSRF-Sperre und Berliner Altersgrenze im Browser geprüft.');
  } finally {
    await browser.close();
  }
}

main().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
