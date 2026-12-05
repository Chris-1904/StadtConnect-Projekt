const assert = require('node:assert/strict');
const { launchBrowser } = require('./browser.cjs');
const { items } = require('../data/catalog.json');

async function main() {
  const origin = new URL(process.argv[2]).origin;
  const browser = await launchBrowser();
  try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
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
    assert.deepEqual(errors, []);
    console.log('Compose-Smoke-Test bestanden. Karte, 25 Orte, Ortsdetails und REST-Antwort unter derselben Origin geprüft.');
  } finally {
    await browser.close();
  }
}

main().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
