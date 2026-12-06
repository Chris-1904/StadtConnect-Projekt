'use strict';

class ApiError extends Error {
  constructor(status, problem = {}, retryAfter = null) {
    super('API-Anfrage fehlgeschlagen');
    this.status = status;
    this.code = problem.code || problem.error;
    this.errors = problem.errors || [];
    this.retryAfter = retryAfter;
  }
}

const api = (() => {
  let session = null;
  let authOperation = null;
  let expiryTimer;
  let sessionChanged = () => {};

  async function request(path, { method = 'GET', body, token, cookie = false, signal } = {}) {
    const headers = { Accept: 'application/json, application/problem+json' };
    if (path.startsWith('/api/auth/')) headers['X-StadtConnect-Intent'] = 'same-origin';
    if (body !== undefined) headers['Content-Type'] = 'application/json';
    if (token) headers.Authorization = 'Bearer ' + token;
    let response;
    try {
      response = await fetch(path, {
        method, headers, body: JSON.stringify(body), signal,
        mode: 'same-origin', credentials: cookie ? 'same-origin' : 'omit',
        redirect: 'error', cache: 'no-store', referrerPolicy: 'no-referrer'
      });
    } catch (error) {
      if (error.name === 'AbortError') throw error;
      throw new ApiError(0);
    }
    if (response.status === 204) return;
    const data = await response.json().catch(() => null);
    if (!response.ok) throw new ApiError(response.status, data || {}, response.headers.get('Retry-After'));
    if (data === null) throw new ApiError(0);
    return data;
  }

  function setSession(next, reason) {
    const changed = session?.sessionId !== next?.sessionId;
    session = next;
    clearTimeout(expiryTimer);
    if (next) expiryTimer = setTimeout(() => {
      if (session === next) setSession(null, 'expired');
    }, Math.max(0, Date.parse(next.sessionExpiresAt) - Date.now()));
    if (changed) sessionChanged(reason);
  }

  function auth(task) {
    if (authOperation) return Promise.reject(new ApiError(0, { code: 'AUTH_BUSY' }));
    authOperation = task().finally(() => { authOperation = null; });
    return authOperation;
  }

  async function restore() {
    try {
      setSession(await request('/api/auth/session/restore', { method: 'POST', cookie: true }), 'restored');
      return session;
    } catch (error) {
      if (error.status !== 401) throw error;
      setSession(null, 'expired');
      return null;
    }
  }

  async function withBearer(path, options = {}) {
    const previous = session;
    if (!previous) throw new ApiError(401, { code: 'AUTH_REQUIRED' });
    if (authOperation) await authOperation;
    if (session?.sessionId === previous.sessionId &&
        Date.parse(session.accessTokenExpiresAt) <= Date.now() + 5000) await auth(restore);
    if (session?.sessionId !== previous.sessionId) throw new ApiError(401, { code: 'SESSION_CHANGED' });
    const current = session;
    try {
      const result = await request(path, { ...options, token: current.accessToken });
      if (path !== '/api/auth/logout' && session?.sessionId !== current.sessionId) {
        throw new ApiError(401, { code: 'SESSION_CHANGED' });
      }
      return result;
    } catch (error) {
      if (error.code !== 'AUTH_INVALID_TOKEN' || session?.sessionId !== current.sessionId) throw error;
      if (session === current) {
        if (authOperation) await authOperation;
        else await auth(restore);
      }
      if (session?.sessionId !== current.sessionId) throw new ApiError(401, { code: 'SESSION_CHANGED' });
      if (!options.method) {
        const result = await request(path, { ...options, token: session.accessToken });
        if (session?.sessionId !== current.sessionId) throw new ApiError(401, { code: 'SESSION_CHANGED' });
        return result;
      }
      throw new ApiError(401, { code: 'ACTION_RETRY' });
    }
  }

  const meetup = id => '/api/meetups/' + encodeURIComponent(id);
  return {
    onSessionChange(listener) { sessionChanged = listener; },
    account: () => session?.account,
    restore: () => auth(restore),
    register: body => request('/api/auth/register', { method: 'POST', body }),
    login: body => auth(async () => {
      try {
        setSession(await request('/api/auth/login', { method: 'POST', body, cookie: true }), 'login');
      } catch (error) {
        if (error.status !== 0 || !await restore()) throw error;
      }
    }),
    async logout() {
      const id = session?.sessionId;
      try {
        await withBearer('/api/auth/logout', { method: 'POST' });
      } catch (error) {
        if (error.code === 'ACTION_RETRY') await withBearer('/api/auth/logout', { method: 'POST' });
        else if (session) throw error;
      }
      if (session?.sessionId === id) setSession(null, 'logout');
    },
    places: () => request('/api/places'),
    meetups: (params, signal) => request('/api/meetups?' + params, { signal }),
    meetup: (id, signal) => request(meetup(id), { signal }),
    create: body => withBearer('/api/meetups', { method: 'POST', body }),
    participation: (id, signal) => withBearer(meetup(id) + '/participants/me', { signal }),
    join: id => withBearer(meetup(id) + '/participants', { method: 'POST' }),
    withdraw: id => withBearer(meetup(id) + '/participants/me', { method: 'DELETE' })
  };
})();
