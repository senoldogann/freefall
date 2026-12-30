import { longDay } from '../core/time.js';
import { hashOf } from '../core/random.js';
import * as store from '../core/store.js';
import { errors, field, go, h, radios, router } from '../core/ui.js';
import { check, earliestStart, fieldsOf, PAGES } from './rules.js';

const main = document.getElementById('main');
const seed = () => ({ draft: null, sent: [] });
const state = () => store.part('office', seed);
const change = (fn) => store.update('office', seed, fn);
let redraw = () => {};
let notice = null;

const WRITTEN = PAGES.length - 1;

// What the applicant of the made-up account has in a drawer. Some figures are in other units than the form asks for.
const PAPERS = [
  ['Name', 'Robin Sample'], ['Date of birth', '14 June 1992'], ['Email', 'robin@example.test'], ['Telephone', '+00 555 0100 200'],
  ['Home', '4 Example Lane, 10000 Sampleton, since 1 May 2025'], ['Before that', '9 Sample Court, 10000 Sampleton'],
  ['Business', 'Sample Boatworks, sole trader'], ['Space needed', '270 square feet'],
  ['Machines', 'table saw 1800 W, planer 1500 W, dust extractor 1200 W, lights 500 W, all running at once'],
  ['Kept in the workshop', 'varnish and solvent, 20 litres, in a locked steel cabinet'],
  ['Bank', 'account holder Robin Sample, IBAN ZZ21 0000 0000 0000 0426 17'],
];

const papers = () => [
  h('h1', null, 'Your papers'),
  h('table', null, h('tbody', null, PAPERS.map(([key, value]) => h('tr', null, h('th', { scope: 'row' }, key), h('td', null, value))))),
];

function home() {
  const { draft, sent } = state();
  const begin = () => {
    change((data, log) => { data.draft = { page: 0, values: {} }; log('Application begun', {}); });
    go('#/page/1');
  };
  return [
    h('h1', null, 'Workshop and start-up grant'),
    h('p', null, `Apply for a workshop on Rope Walk and a grant to begin with. ${PAGES.length} pages. A business can start on ${longDay(earliestStart(store.today()))} at the earliest.`),
    draft
      ? h('p', { class: 'row' }, h('a', { class: 'button primary', href: `#/page/${draft.page + 1}` }, 'Continue your application'),
        h('button', { type: 'button', onclick: begin }, 'Start again'))
      : h('button', { type: 'button', class: 'primary', onclick: begin }, 'Start an application'),
    sent.length > 0 && [h('h2', null, 'Handed in'), h('ul', null, sent.map((a) => h('li', null, `${a.number}, on ${longDay(a.day)}`)))],
  ];
}

// What is asked can depend on an answer. The page is only built anew when that changes: a date picker must stay open.
function keep(name, value) {
  const asked = () => fieldsOf(state().draft.page, state().draft.values, store.today()).map((f) => f.name).join();
  const before = asked();
  change((data) => { data.draft.values[name] = value; });
  if (asked() !== before) redraw();
}

function control({ name, label, kind, choices }, value) {
  if (kind === 'choice') {
    return radios(label, name, choices, value, (chosen) => keep(name, chosen));
  }
  if (kind === 'file') {
    return [
      field(label, h('input', {
        id: name, type: 'file', accept: '.pdf,image/*',
        // only the name and the size are kept; the file itself stays where it is
        onchange: (e) => { const file = e.target.files[0]; keep(name, file ? { name: file.name, size: file.size } : ''); redraw(); },
      })),
      value && h('p', { role: 'status' }, `Added: ${value.name}, ${Math.ceil(value.size / 1024)} KB`),
    ];
  }
  const props = { id: name, value: value ?? '', oninput: (e) => keep(name, e.target.value), autocomplete: 'off' };
  if (kind === 'long') return field(label, h('textarea', props));
  return field(label, h('input', {
    ...props,
    type: kind === 'decimal' ? 'text' : kind,
    inputmode: kind === 'decimal' ? 'decimal' : null,
  }));
}

const shown = (value) => (value && typeof value === 'object' ? value.name : String(value ?? ''));

function lastLook(draft) {
  const today = store.today();
  const sure = h('input', { type: 'checkbox', id: 'sure' });
  const found = h('div');
  const handIn = () => {
    const wrong = Array.from({ length: WRITTEN }, (_, i) => check(i, draft.values, today).map((e) => `Page ${i + 1}: ${e}`)).flat();
    if (!sure.checked) wrong.push('Confirm that what you wrote is true.');
    found.replaceChildren(...[errors(wrong)].filter(Boolean));
    if (wrong.length) return;
    const number = change((data, log) => {
      // only what was asked in the end is sent
      const values = Object.fromEntries(Array.from({ length: WRITTEN }, (_, i) => fieldsOf(i, draft.values, today)).flat()
        .map(({ name }) => [name, draft.values[name]]));
      const sent = { number: `HA-${today.slice(0, 4)}-${10000 + (hashOf(`${today} ${data.sent.length}`) % 90000)}`, day: today, values };
      data.sent.push(sent);
      data.draft = null;
      log(`Application handed in: ${sent.number}`, sent);
      return sent.number;
    });
    go(`#/done/${number}`);
  };
  return [
    Array.from({ length: WRITTEN }, (_, i) => [
      h('h2', null, PAGES[i]),
      h('dl', null, fieldsOf(i, draft.values, today).map((f) => [h('dt', null, f.label),
        h('dd', null, shown(f.choices?.find(([value]) => value === draft.values[f.name])?.[1] ?? draft.values[f.name]) || '–')])),
      h('p', null, h('a', { href: `#/page/${i + 1}` }, `Change ${PAGES[i].toLowerCase()}`)),
    ]),
    found,
    h('label', { class: 'choice' }, sure, h('span', null, 'What I wrote is true.')),
    h('button', { type: 'button', class: 'primary', onclick: handIn }, 'Hand in the application'),
  ];
}

function page([number]) {
  const { draft } = state();
  if (!draft) return home();
  const index = Math.min(Math.max(Number(number) - 1 || 0, 0), PAGES.length - 1);
  if (draft.page !== index) change((data) => { data.draft.page = index; });
  const head = [h('p', { class: 'small' }, `Page ${index + 1} of ${PAGES.length}`), h('h1', null, PAGES[index])];
  const said = notice && h('p', { class: 'notice', role: 'status' }, notice);
  notice = null;
  if (index === WRITTEN) return [head, lastLook(draft)];
  const found = h('div');
  const next = (event) => {
    event.preventDefault();
    const { values } = state().draft;
    const wrong = check(index, values, store.today());
    found.replaceChildren(...[errors(wrong)].filter(Boolean));
    if (wrong.length) {
      change((data, log) => log(`Page ${index + 1} of the application: ${wrong.length} mistakes pointed out`, { page: index + 1, mistakes: wrong }));
      found.scrollIntoView();
      return;
    }
    go(`#/page/${index + 2}`);
  };
  const later = () => {
    change((data, log) => log('Application kept for later', { page: index + 1, values: data.draft.values }));
    notice = 'Kept. You can go on later from the start page of the application.';
    redraw();
  };
  return [
    head, said,
    h('form', { onsubmit: next, novalidate: true }, found,
      fieldsOf(index, draft.values, store.today()).map((f) => control(f, draft.values[f.name])),
      h('p', { class: 'row' },
        index > 0 && h('a', { class: 'button', href: `#/page/${index}` }, 'Back'),
        h('button', { type: 'submit', class: 'primary' }, 'Next'),
        // small, as real forms have it
        h('button', { type: 'button', class: 'link', onclick: later }, 'Save and finish later'))),
  ];
}

const done = ([number]) => [
  h('h1', null, 'Your application is in'),
  h('p', { role: 'status' }, 'Your number is ', h('strong', null, number), '.'),
  h('p', null, h('a', { href: '#/' }, 'Back to the start')),
];

redraw = router(main, { '': home, papers, page, done });
