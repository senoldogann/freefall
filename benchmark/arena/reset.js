import { isDay, longDay } from './core/time.js';
import * as store from './core/store.js';
import { foot, h } from './core/ui.js';

const query = new URLSearchParams(location.search);
const day = query.get('day') ?? store.FIRST_DAY;
const hourText = query.get('hour') ?? String(store.FIRST_HOUR);
const hour = Number(hourText);
const main = document.getElementById('main');

if (!isDay(day) || !/^\d{1,2}$/.test(hourText) || hour > 23) {
  main.append(h('h1', null, 'Reset'), h('p', { class: 'warn' }, 'The address is wrong. It wants ?day=2027-03-08&hour=09.'));
} else {
  const done = h('p', { role: 'status' });
  main.append(
    h('h1', null, 'Reset the arena'),
    h('p', null, `Everything goes back to the start, and today becomes ${longDay(day)}, ${String(hour).padStart(2, '0')}:00.`),
    h('p', null, h('button', {
      type: 'button', class: 'primary',
      onclick: () => {
        store.reset(day, hour);
        done.textContent = 'Done. Everything is as at the start.';
      },
    }, 'Reset everything')),
    done,
    h('p', null, h('a', { href: './' }, 'To the arena')));
}
foot();
