const assert = require('node:assert/strict');
const { launchBrowser } = require('./browser.cjs');
const { origin, routeFrontend } = require('./frontend-fixture.cjs');
const { items } = require('../data/catalog.json');

async function main() {
  const browser = await launchBrowser();
  try {
    let calls = 0;
    let failed = false;
    const context = await browser.newContext({ viewport: { width: 1440, height: 1000 }, reducedMotion: 'reduce' });
    await routeFrontend(context, url => failed && url.pathname === '/api/places' ?
      { status: 503, json: { error: 'places_unavailable' } } : undefined,
    () => calls++);
    await context.addInitScript(() => {
      const old = [{ id: 'demo-ort', name: 'Fiktiver Ort', sourceKind: 'osm', real: false }];
      localStorage.setItem('stadtconnect_osm_study_v3', JSON.stringify({ items: old, at: Date.now() }));
      localStorage.setItem('stadtconnect_students_v3', JSON.stringify({ places: old, activities: [{ title: 'Altes Treffen' }] }));
    });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', error => errors.push(error.message));
    await page.goto(origin);
    await page.locator('.place-row').first().waitFor();
    assert.equal(await page.locator('.place-row').count(), 25);
    for (const district of ['Lindenhof','Neckarau','Rheinau']) {
      await page.locator('[data-filter=place-district]').selectOption(district);
      assert.equal(await page.locator('.place-row').count(), items.filter(item => item.district === district).length);
      assert.ok(await page.evaluate(() => markerIndex.size === filteredPlaces().length));
      assert.ok(await page.evaluate(name => LOCAL_DATA.boundaries.features.find(f => f.properties.name === name)
        .geometry.coordinates.flat(2).every(p => leafletMap.getBounds().contains([p[1],p[0]])), district));
    }
    await page.locator('[data-filter=district-outlines]').uncheck();
    assert.ok(await page.evaluate(() => !leafletMap.hasLayer(boundaryLayer)));
    failed = true;
    await page.locator('[data-action=reload-places]').click();
    await page.getByText('Ortsdaten nicht erreichbar').waitFor();
    assert.equal(await page.locator('.place-row').count(), 0);
    assert.ok(await page.evaluate(() => markerIndex.size === 0));
    assert.equal(calls, 0, 'Kein direkter Overpass-Aufruf');
    assert.equal(await page.getByText('Fiktiver Ort').count(), 0);
    failed = false;
    await page.getByRole('button', { name: 'Erneut versuchen', exact: true }).click();
    await page.locator('.place-row').first().waitFor();
    const missing = await browser.newContext();
    await routeFrontend(missing, url => url.pathname === '/data/catalog.js' ?
      { contentType: 'text/javascript', body: 'globalThis.STADT_DATA={boundaries:{features:[]}};' } : undefined);
    const noBoundary = await missing.newPage();
    await noBoundary.goto(origin);
    await noBoundary.getByText(/Amtliche Bezirksgrenzen fehlen/).waitFor();
    await noBoundary.waitForFunction(() => !placesLoading);
    assert.equal(await noBoundary.locator('.place-row').count(), 0);
    assert.deepEqual(errors, []);
    console.log('Geografie-Browser bestanden. API-Orte, amtliche Grenzen, Marker, Fehler/Wiederholung und Ausschluss lokaler Altdaten.');
  } finally { await browser.close(); }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
