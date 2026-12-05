const assert = require('node:assert/strict');
const { createServer } = require('node:http');
const { once } = require('node:events');
const { launchBrowser } = require('./browser.cjs');

const origin = new URL(process.argv[2]).origin;
const tls = origin.startsWith('https:');
const cookieName = tls ? '__Host-stadtconnect_restore' : 'stadtconnect_dev_restore';
const prefix = tls ? 'https' : 'http';
const email = `s13-browser-${prefix}@stud.th-mannheim.de`;
const password = 'synthetic browser authentication password';
const fixture = '/__s13_auth_probe';
const auth = '/api/auth';

async function post(page, path, { data, bearer, intent = true } = {}) {
  return page.evaluate(async ({ path, data, bearer, intent }) => {
    const headers = {};
    if (intent) headers['X-StadtConnect-Intent'] = 'same-origin';
    if (data !== undefined) headers['Content-Type'] = 'application/json';
    if (bearer) headers.Authorization = `Bearer ${bearer}`;
    const res = await fetch(path, {
      method: 'POST', headers, cache: 'no-store',
      credentials: bearer ? 'omit' : 'same-origin',
      body: data === undefined ? undefined : JSON.stringify(data),
      signal: AbortSignal.timeout(10_000),
    });
    return { status: res.status, cache: res.headers.get('cache-control'),
      requestId: res.headers.get('x-request-id'), data: res.status === 204 ? null : await res.json() };
  }, { path, data, bearer, intent });
}

function expectStatus(response, status, code) {
  assert.equal(response.status, status);
  assert.equal(response.cache, 'no-store');
  assert.match(response.requestId, /^[0-9a-f-]{36}$/);
  if (code) {
    assert.equal(response.data.code, code);
    assert.equal(response.data.requestId, response.requestId);
  }
  return response.data;
}

async function observeCrossSiteForm(context, page) {
  const session = await context.newCDPSession(page);
  await session.send('Network.enable');
  let formId;
  const wireRequests = new Map();
  let resolveForm;
  const form = new Promise(resolve => { resolveForm = resolve; });
  session.on('Network.requestWillBeSent', event => {
    if (event.request.method === 'POST' && event.request.url === origin + auth + '/session/restore') {
      formId = event.requestId;
      if (wireRequests.has(formId)) resolveForm(wireRequests.get(formId));
    }
  });
  session.on('Network.requestWillBeSentExtraInfo', event => {
    wireRequests.set(event.requestId, event);
    if (event.requestId === formId) resolveForm(event);
  });
  return { session, form };
}

async function pauseResponse(context, page, path) {
  const session = await context.newCDPSession(page);
  await session.send('Fetch.enable', {
    patterns: [{ urlPattern: origin + path, requestStage: 'Response' }],
  });
  const paused = once(session, 'Fetch.requestPaused').then(([event]) => event);
  return { session, paused };
}

async function main() {
  const spki = process.env.STADTCONNECT_TEST_TLS_SPKI;
  if (tls && !spki) throw new Error('Das HTTPS-Testzertifikat benötigt einen SPKI-Fingerabdruck.');
  const browser = await launchBrowser({ args: tls ? [`--ignore-certificate-errors-spki-list=${spki}`] : [] });
  const external = createServer((_request, response) => {
    response.writeHead(200, { 'Content-Type': 'text/html' });
    response.end('<!doctype html><title>Fremde Test-Origin</title>');
  });
  external.listen(0, '127.0.0.1');
  await once(external, 'listening');
  try {
    const context = await browser.newContext();
    await context.route(`**${fixture}`, route => route.fulfill({
      contentType: 'text/html', body: '<!doctype html><title>S1.3 Auth-Testclient</title>',
    }));
    const first = await context.newPage();
    const second = await context.newPage();
    await Promise.all([first.goto(origin + fixture), second.goto(origin + fixture)]);
    expectStatus(await post(first, auth + '/session/restore'), 401, 'SESSION_NOT_RESTORABLE');
    expectStatus(await post(first, auth + '/register', {
      data: { displayName: 'Browserprobe S1.3', email, birthDate: '2000-02-29', password },
    }), 201);
    const login = await Promise.all([
      first.waitForResponse(r => r.url().endsWith(auth + '/login')),
      post(first, auth + '/login', { data: { email: email.toUpperCase(), password } }),
    ]);
    const issued = expectStatus(login[1], 200);
    const setCookie = await login[0].headerValue('set-cookie');
    assert.ok(setCookie?.startsWith(cookieName + '='));
    assert.match(setCookie, /; Path=\/; HttpOnly; SameSite=Strict; Max-Age=86400/);
    assert.equal(/; Secure(?:;|$)/.test(setCookie), tls);
    assert.equal(/domain=/i.test(setCookie), false);
    const cookies = await context.cookies(origin);
    assert.equal(cookies.length, 1);
    const cookie = cookies[0];
    assert.equal(cookie.name, cookieName);
    assert.equal(cookie.httpOnly, true);
    assert.equal(cookie.secure, tls);
    assert.equal(cookie.sameSite, 'Strict');
    assert.equal(cookie.path, '/');
    assert.equal(cookie.domain, new URL(origin).hostname);
    assert.ok(cookie.value !== issued.accessToken);

    const lostPath = auth + '/session/restore';
    const lost = await pauseResponse(context, first, lostPath);
    const interrupted = post(first, lostPath).catch(() => null);
    const interruptedResponse = await Promise.race([lost.paused, interrupted]);
    assert.equal(interruptedResponse?.responseStatusCode, 200);
    await lost.session.send('Fetch.failRequest', {
      requestId: interruptedResponse.requestId, errorReason: 'Aborted',
    });
    assert.equal(await interrupted, null);
    await lost.session.detach();

    await first.reload();
    const pair = await Promise.all([first, second].map(page => post(page, auth + '/session/restore')));
    const restored = pair.map(result => expectStatus(result, 200));
    for (const grant of restored) {
      assert.equal(grant.sessionId, issued.sessionId);
      assert.equal(grant.sessionExpiresAt, issued.sessionExpiresAt);
      assert.deepEqual(grant.account, issued.account);
    }
    assert.equal(new Set([issued, ...restored].map(grant => grant.accessToken)).size, 3);

    expectStatus(await post(second, auth + '/session/restore', { intent: false }), 403, 'CSRF_REJECTED');
    expectStatus(await post(second, auth + '/logout'), 401, 'AUTH_REQUIRED');
    assert.deepEqual(await first.evaluate(async () => ({
      cookie: document.cookie, local: localStorage.length, session: sessionStorage.length,
      caches: await caches.keys(), href: location.pathname,
    })), { cookie: '', local: 0, session: 0, caches: [], href: fixture });

    const foreign = await context.newPage();
    // Ein anderer Host ist beim Browser-SameSite-Vergleich tatsächlich Cross-Site.
    const foreignOrigin = `http://localhost:${external.address().port}`;
    await foreign.goto(foreignOrigin);
    const blocked = await foreign.evaluate(async url => {
      try {
        await fetch(url, { method: 'POST', credentials: 'include',
          headers: { 'X-StadtConnect-Intent': 'same-origin' } });
        return false;
      } catch {
        return true;
      }
    }, origin + auth + '/session/restore');
    assert.equal(blocked, true);
    const observation = await observeCrossSiteForm(context, foreign);
    const formResponse = foreign.waitForResponse(r =>
      r.url() === origin + auth + '/session/restore' && r.request().method() === 'POST');
    await foreign.evaluate(url => {
      const form = document.createElement('form');
      form.method = 'POST';
      form.action = url;
      document.body.append(form);
      form.submit();
    }, origin + auth + '/session/restore');
    const sent = await formResponse;
    assert.equal(sent.status(), 403);
    let probeTimeout;
    const wire = await Promise.race([
      observation.form,
      new Promise((_resolve, reject) => {
        probeTimeout = setTimeout(() => reject(new Error('Netzwerkbeleg für das Fremdformular fehlt')), 5000);
      }),
    ]).finally(() => clearTimeout(probeTimeout));
    await observation.session.detach();
    const formHeaders = Object.fromEntries(Object.entries(wire.headers).map(([name, value]) => [name.toLowerCase(), value]));
    assert.equal(formHeaders.origin, foreignOrigin);
    if (formHeaders['sec-fetch-site']) assert.equal(formHeaders['sec-fetch-site'], 'cross-site');
    assert.equal(formHeaders.cookie, undefined);
    assert.ok(wire.associatedCookies.some(item => item.cookie.name === cookieName
      && item.blockedReasons.some(reason => reason.includes('SameSiteStrict'))));
    assert.equal((await sent.json()).code, 'CSRF_REJECTED');

    // Der serverseitige Logout ist abgeschlossen, seine Antwort kommt erst nach einem neuen Login an.
    const logoutPath = auth + '/logout';
    const logout = await pauseResponse(context, first, logoutPath);
    const pending = post(first, logoutPath, { bearer: restored[0].accessToken })
      .catch(() => ({ status: 0 }));
    const paused = await Promise.race([logout.paused, pending]);
    assert.equal(paused.responseStatusCode, 204);
    const replacement = expectStatus(await post(second, auth + '/login', { data: { email, password } }), 200);
    assert.notEqual(replacement.sessionId, issued.sessionId);
    await logout.session.send('Fetch.continueResponse', { requestId: paused.requestId });
    expectStatus(await pending, 204);
    await logout.session.detach();
    const stillCurrent = expectStatus(await post(first, auth + '/session/restore'), 200);
    assert.equal(stillCurrent.sessionId, replacement.sessionId);
    expectStatus(await post(second, auth + '/logout', { bearer: restored[1].accessToken }), 401, 'AUTH_INVALID_TOKEN');
    expectStatus(await post(second, auth + '/logout', { bearer: stillCurrent.accessToken }), 204);
    expectStatus(await post(first, auth + '/session/restore'), 401, 'SESSION_NOT_RESTORABLE');
    console.log(`S1.3 Browser ${prefix}: Cookie, Reload, zwei Tabs, verlorene Restore-Antwort, CSRF, Logout-Rennen und Speichergrenzen geprüft.`);
  } finally {
    external.close();
    await browser.close();
  }
}

main().catch(error => {
  // Keine Request- oder Response-Objekte mit Credential-Werten ausgeben.
  const frames = error.stack?.split('\n').filter(line => line.includes('at main') || line.includes('at expectStatus'));
  console.error('S1.3 Browser-Test fehlgeschlagen', error.code || error.name, frames?.join('\n') || '');
  process.exitCode = 1;
});
