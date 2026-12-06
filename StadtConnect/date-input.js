'use strict';

const dateInput = (() => {
  const format = iso => iso.split('-').reverse().join('.');
  function parse(value) {
    if (!/^\d{2}\.\d{2}\.\d{4}$/.test(value)) return null;
    const iso = value.split('.').reverse().join('-');
    const date = new Date(iso + 'T12:00:00Z');
    return iso.startsWith('0000') || !Number.isFinite(+date) ||
      date.toISOString().slice(0, 10) !== iso ? null : iso;
  }

  const monthLabel = new Intl.DateTimeFormat('de-DE', {
    month: 'long', year: 'numeric', timeZone: 'UTC'
  });
  const dayLabel = new Intl.DateTimeFormat('de-DE', {
    dateStyle: 'full', timeZone: 'UTC'
  });
  const weekdays = ['Montag', 'Dienstag', 'Mittwoch', 'Donnerstag', 'Freitag', 'Samstag', 'Sonntag'];

  function render(calendar, month) {
    const [year, number] = month.split('-');
    const first = new Date(month + '-01T12:00:00Z');
    const last = new Date(first);
    last.setUTCMonth(Number(number), 0);
    const leading = (first.getUTCDay() + 6) % 7;
    const selected = parse(calendar.parentElement.querySelector('input').value);
    const today = berlinTime.day();
    calendar.dataset.month = month;
    calendar.querySelector('[data-month-label]').textContent = monthLabel.format(first);
    calendar.querySelector('[data-month-step="-1"]').disabled = month === '0001-01';
    calendar.querySelector('[data-month-step="1"]').disabled = month === '9999-12';
    const days = Array.from({ length: last.getUTCDate() }, (_, index) => {
      const day = index + 1;
      const iso = year + '-' + number + '-' + String(day).padStart(2, '0');
      return `<button type="button" data-calendar-day="${iso}" aria-label="${dayLabel.format(new Date(iso + 'T12:00:00Z'))}" aria-pressed="${iso === selected}" ${iso === today ? 'aria-current="date"' : ''}>${day}</button>`;
    });
    calendar.querySelector('.calendar-days').innerHTML =
      weekdays.map(day => `<abbr title="${day}">${day.slice(0, 2)}</abbr>`).join('') +
      '<span></span>'.repeat(leading) + days.join('');
  }

  document.addEventListener('toggle', event => {
    const calendar = event.target;
    if (calendar.matches('.date-calendar') && calendar.open) {
      const input = calendar.parentElement.querySelector('input');
      render(calendar, (parse(input.value) || berlinTime.day()).slice(0, 7));
    }
  }, true);

  document.addEventListener('click', event => {
    const button = event.target.closest('[data-month-step], [data-calendar-day]');
    if (!button) return;
    const calendar = button.closest('.date-calendar');
    if (button.dataset.monthStep) {
      const first = new Date(calendar.dataset.month + '-01T12:00:00Z');
      first.setUTCMonth(first.getUTCMonth() + Number(button.dataset.monthStep));
      render(calendar, first.toISOString().slice(0, 7));
      if (button.disabled) calendar.querySelector('summary').focus();
      return;
    }
    const input = calendar.parentElement.querySelector('input');
    input.value = format(button.dataset.calendarDay);
    calendar.open = false;
    input.focus();
    input.dispatchEvent(new Event('input', { bubbles: true }));
    input.dispatchEvent(new Event('change', { bubbles: true }));
  });

  document.addEventListener('keydown', event => {
    if (event.key !== 'Escape') return;
    const calendar = event.target.closest('.date-field')?.querySelector('.date-calendar[open]');
    if (!calendar) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    calendar.open = false;
    calendar.querySelector('summary').focus();
  });

  return { format, parse };
})();
