const fs = require('node:fs/promises');
const path = require('node:path');
const { items } = require('../data/catalog.json');

const origin = 'http://stadtconnect.test';
const root = path.resolve(__dirname, '..');
const pixel = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=', 'base64');
const guest = { status: 401, json: { code: 'SESSION_NOT_RESTORABLE' } };
const signedIn = { json: {
  account: { id: 'synthetic', displayName: 'Synthetisches Testkonto' },
  sessionId: 'synthetic-session', accessToken: 'synthetic-bearer',
  accessTokenExpiresAt: new Date(Date.now() + 600000).toISOString(),
  sessionExpiresAt: new Date(Date.now() + 86400000).toISOString()
} };

async function routeFrontend(context, api = () => undefined, external = () => {}) {
  await context.route('**/*', async route => {
    const url = new URL(route.request().url());
    if (url.hostname === 'basemaps.cartocdn.com') return route.fulfill({ contentType: 'image/png', body: pixel });
    if (url.origin !== origin) {
      external(url);
      return route.abort();
    }
    const overridden = await api(url, route.request());
    if (overridden) return route.fulfill(overridden);
    if (url.pathname === '/api/places') return route.fulfill({ json: items });
    if (url.pathname === '/api/meetups') return route.fulfill({ json: { items: [], nextCursor: null } });
    if (url.pathname === '/api/auth/session/restore') return route.fulfill(guest);
    const file = path.resolve(root, url.pathname === '/' ? 'index.html' : decodeURIComponent(url.pathname.slice(1)));
    if (!file.startsWith(root + path.sep)) return route.fulfill({ status: 403 });
    const types = { '.js': 'text/javascript', '.css': 'text/css', '.html': 'text/html', '.png': 'image/png' };
    try {
      return await route.fulfill({ body: await fs.readFile(file), contentType: types[path.extname(file)] || 'text/plain' });
    } catch {
      return route.fulfill({ status: 404 });
    }
  });
}

module.exports = { origin, routeFrontend, signedIn };
