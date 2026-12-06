'use strict';

const berlinTime = (() => {
  const zone = 'Europe/Berlin';
  const calendar = new Intl.DateTimeFormat('sv-SE', {
    timeZone: zone, year: 'numeric', month: '2-digit', day: '2-digit',
    hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23'
  });
  const wall = instant => calendar.format(instant).replace(' ', 'T');
  return {
    day: (instant = Date.now()) => wall(instant).slice(0, 10),
    addDays(day, offset) {
      const date = new Date(day + 'T12:00:00Z');
      date.setUTCDate(date.getUTCDate() + offset);
      return date.toISOString().slice(0, 10);
    },
    format(instant, options) {
      return new Intl.DateTimeFormat('de-DE', { ...options, timeZone: zone }).format(new Date(instant));
    },
    // Probe both sides of a possible transition for the IANA offsets, then round-trip each candidate.
    instants(day, time) {
      if (!/^\d{4}-\d{2}-\d{2}$/.test(day) || !/^\d{2}:\d{2}$/.test(time)) return [];
      const local = day + 'T' + time + ':00';
      const naive = Date.parse(local + 'Z');
      if (!Number.isFinite(naive)) return [];
      const offsets = new Set([-86400000, 0, 86400000].map(delta => {
        const sample = naive + delta;
        return Date.parse(wall(sample) + 'Z') - sample;
      }));
      return [...offsets].map(offset => naive - offset)
        .filter(candidate => wall(candidate) === local).sort((a, b) => a - b)
        .map(candidate => new Date(candidate).toISOString());
    }
  };
})();
