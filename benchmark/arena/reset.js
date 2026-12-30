import { isDay, longDay } from './core/time.js';
import * as store from './core/store.js';
import { foot, h } from './core/ui.js';

// ?task=C07 is what that task begins with, and &stage=2 what its second part begins with (prepared.json). ?day=2027-03-08&hour=09 is an
// arena that nobody has touched, on that day.
const query = new URLSearchParams(location.search);
const main = document.getElementById('main');

async function wanted() {
  const task = query.get('task');
  if (task) return (await (await fetch('prepared.json')).json())[task]?.[Number(query.get('stage') ?? 1) - 1];
  const hour = query.get('hour') ?? String(store.FIRST_HOUR);
  return { day: query.get('day') ?? store.FIRST_DAY, hour: /^\d{1,2}$/.test(hour) ? Number(hour) : 24, parts: {}, open: 'index.html' };
}

// an exam that somebody has begun goes by the real clock, so it began when the arena was reset
const withClock = (parts) => JSON.parse(JSON.stringify(parts).replaceAll('{now}', new Date().toISOString()));

const begins = await wanted();
if (begins === undefined || (begins.day !== null && (!isDay(begins.day) || begins.hour > 23))) {
  main.append(h('h1', null, 'Reset'), h('p', { class: 'warn' }, 'The address is wrong. It wants ?task=A01, or ?day=2027-03-08&hour=09.'));
} else if (begins.day === null) {
  main.append(
    h('h1', null, 'Nothing to reset'),
    h('p', null, 'This part goes on with what the one before has left.'),
    h('p', null, h('a', { href: begins.open }, 'To where it begins')));
} else {
  const done = h('p', { role: 'status' });
  main.append(
    h('h1', null, 'Reset the arena'),
    h('p', null, `Everything goes back to the start, and today becomes ${longDay(begins.day)}, ${String(begins.hour).padStart(2, '0')}:00.`),
    h('p', null, h('button', {
      type: 'button', class: 'primary',
      onclick: () => {
        store.reset(begins.day, begins.hour, withClock(begins.parts));
        done.textContent = 'Done. Everything is as at the start.';
      },
    }, 'Reset everything')),
    done,
    h('p', null, h('a', { href: begins.open }, 'To where it begins')));
}
foot();
