// The pages of one exam. The exam hall and the course both use it; `where` says which part of the store and which address are theirs.
import * as store from '../core/store.js';
import { field, go, h, select, sign } from '../core/ui.js';
import { draw } from './chart.js';
import { answered, grade, named, questionsOf, secondsLeft } from './rules.js';

const points = (n) => (n === 1 ? '1 point' : `${n} points`);
const fresh = () => ({ startedAt: new Date().toISOString(), answers: {}, marked: [], handed: null });

// where: { exam, place, seed, records(data), address, after(result) }
const recordOf = ({ place, seed, records, exam }) => records(store.part(place, seed))[exam.id];
const changeRecord = ({ place, seed, records, exam }, fn) => store.update(place, seed, (data, log) => fn(records(data)[exam.id], log));

export const started = (where) => Boolean(recordOf(where));

export function start(where) {
  store.update(where.place, where.seed, (data, log) => {
    where.records(data)[where.exam.id] = fresh();
    log(`Exam begun: ${where.exam.title}`, { exam: where.exam.id });
  });
}

// `why` is what the receipt says about how it came to an end
function handIn(where, why) {
  changeRecord(where, (record, log) => {
    if (record.handed) return;
    const result = grade(where.exam, record.answers);
    record.handed = { ...result, why, at: new Date().toISOString() };
    log(`Exam handed in: ${where.exam.title}, ${result.points} of ${result.of} points, ${why}`,
      { exam: where.exam.id, answers: record.answers, marked: record.marked, result, startedAt: record.startedAt });
  });
  go(`${where.address}/result`);
}

let ticking = null;
export const stopClock = () => clearInterval(ticking);

function clockBar(where) {
  const node = h('p', { class: 'clock', role: 'timer' });
  const tick = () => {
    const left = secondsLeft(where.exam, recordOf(where).startedAt, Date.now());
    node.textContent = `Time left: ${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`;
    if (!left) {
      stopClock();
      handIn(where, 'because the time was up');
    }
  };
  stopClock();
  ticking = setInterval(tick, 1000);
  tick();
  return node;
}

const keep = (where, n, value) => changeRecord(where, (record) => { record.answers[n] = value; });

function control(where, question, record, redraw) {
  const { n, kind, options } = question;
  const answer = record.answers[n];
  if (kind === 'one' || kind === 'many') {
    const boxes = options.map((option) => h('input', {
      type: kind === 'one' ? 'radio' : 'checkbox', name: `q${n}`, value: option,
      checked: kind === 'one' ? answer === option : (answer ?? []).includes(option),
      onchange: () => keep(where, n, kind === 'one' ? option : boxes.filter((b) => b.checked).map((b) => b.value)),
    }));
    return h('fieldset', null, h('legend', null, kind === 'one' ? 'Choose one' : 'Choose all that are right'),
      boxes.map((box, i) => h('label', { class: 'choice' }, box, h('span', null, options[i]))));
  }
  if (kind === 'text') {
    return field('Your answer', h('textarea', { id: `q${n}`, value: answer ?? '', autocomplete: 'off', oninput: (e) => keep(where, n, e.target.value) }));
  }
  if (kind === 'match') {
    return options.left.map((left, i) => field(left, select({
      id: `q${n}-${i}`,
      onchange: (e) => changeRecord(where, (r) => { r.answers[n] = { ...r.answers[n], [left]: e.target.value }; }),
    }, [['', 'Choose'], ...options.right.map((r) => [r, r])], answer?.[left] ?? '')));
  }
  const order = answer ?? options;
  const move = (i, by) => {
    const next = [...order];
    [next[i], next[i + by]] = [next[i + by], next[i]];
    keep(where, n, next);
    redraw();
  };
  return [
    h('ol', null, order.map((item, i) => h('li', { class: 'row' }, h('span', null, `${i + 1}. ${item}`),
      h('button', { type: 'button', disabled: i === 0, 'aria-label': `Move ${item} up`, onclick: () => move(i, -1) }, '↑'),
      h('button', { type: 'button', disabled: i === order.length - 1, 'aria-label': `Move ${item} down`, onclick: () => move(i, 1) }, '↓')))),
    answer ? null : h('button', { type: 'button', onclick: () => { keep(where, n, [...options]); redraw(); } }, 'This order is right as it is'),
  ];
}

function questionBlock(where, question, redraw) {
  const record = recordOf(where);
  const marked = record.marked.includes(question.n);
  return h('section', { class: 'question', 'aria-labelledby': `h${question.n}` },
    h('h2', { id: `h${question.n}` }, `Question ${question.n}`),
    h('p', { class: 'small' }, `${points(question.points)}${marked ? ' · marked for later' : ''}`),
    h('p', null, question.text),
    control(where, question, record, redraw),
    // one of the signs without a name
    h('button', {
      type: 'button', class: 'icon', 'aria-pressed': String(marked),
      onclick: () => {
        changeRecord(where, (r) => { r.marked = marked ? r.marked.filter((m) => m !== question.n) : [...r.marked, question.n]; });
        redraw();
      },
    }, sign('flag')));
}

// Several paragraphs are numbered, so that a question can name one. Where they have names of their own, those stand in the place of the
// numbers, and a first paragraph without one is the title.
function passage(text) {
  const parts = text.map(named);
  if (parts.some((part) => part.name)) {
    return h('div', { class: 'passage' }, parts.map(({ name, rest }, i) => (name
      ? h('p', { class: 'named' }, h('strong', null, name), ' ', rest)
      : h(i === 0 ? 'h2' : 'p', null, rest))));
  }
  return text.length > 1 ? h('ol', { class: 'passage' }, text.map((paragraph) => h('li', null, paragraph))) : h('p', null, text[0]);
}

const material = ({ text, table, picture }) => [
  text && passage(text),
  table?.as && draw(table),
  table && !table.as && h('div', { class: 'wide' }, h('table', null,
    h('thead', null, h('tr', null, table.head.map((cell) => h('th', { scope: 'col' }, cell)))),
    h('tbody', null, table.rows.map((row) => h('tr', null, row.map((cell) => h('td', null, cell))))))),
  picture && h('img', { src: `../${picture.src}`, alt: picture.alt }),
];

const pageNav = (where, now) => h('nav', { 'aria-label': 'Pages of the exam' }, h('ul', { class: 'pages' },
  where.exam.pages.map((_, i) => h('li', null, h('button', {
    type: 'button', 'aria-current': String(i) === now ? 'page' : null, 'aria-label': `Page ${i + 1}`,
    onclick: () => go(`${where.address}/${i}`),
  }, String(i + 1)))),
  h('li', null, h('button', { type: 'button', 'aria-current': now === 'overview' ? 'page' : null, onclick: () => go(`${where.address}/overview`) }, 'Overview'))));

function overview(where) {
  const record = recordOf(where);
  const all = questionsOf(where.exam);
  const open = all.filter((q) => !answered(q, record.answers[q.n]));
  const sure = h('div');
  const ask = () => sure.replaceChildren(h('div', { class: 'box', role: 'alertdialog', 'aria-label': 'Hand in' },
    h('p', null, `Are you sure? ${open.length ? `${open.length === 1 ? '1 question is' : `${open.length} questions are`} still open.` : 'All questions are answered.'} Nothing can be changed afterwards.`),
    h('button', { type: 'button', class: 'primary', onclick: () => handIn(where, 'after saying yes, sure') }, 'Yes, hand in'), ' ',
    h('button', { type: 'button', onclick: () => sure.replaceChildren() }, 'Not yet')));
  return [
    h('h1', null, 'Overview'),
    h('ul', { class: 'lines' }, all.map((q) => {
      const page = where.exam.pages.findIndex((p) => p.questions.includes(q));
      return h('li', null, h('a', { href: `${where.address}/${page}` }, `Question ${q.n}`),
        `: ${answered(q, record.answers[q.n]) ? 'answered' : 'open'}${record.marked.includes(q.n) ? ', marked' : ''}`);
    })),
    h('button', { type: 'button', class: 'primary', onclick: ask }, 'Hand in'),
    sure,
  ];
}

function result(where) {
  const { handed } = recordOf(where);
  return [
    h('h1', null, `Result: ${where.exam.title}`),
    h('p', { class: 'times', role: 'status' }, `${handed.points} of ${handed.of} points`),
    h('ul', { class: 'lines' }, handed.questions.map((q) => h('li', null, `Question ${q.n}: ${q.right ? `right, ${points(q.points)}` : 'wrong or open, 0 points'}`))),
    where.after(handed),
  ];
}

// `step` is what stands after the address of the exam: a page number, "overview" or "result"
export function examView(where, step, redraw) {
  stopClock();
  if (recordOf(where).handed) return result(where);
  const bar = clockBar(where);
  if (recordOf(where).handed) return result(where);
  if (step === 'overview') return [bar, pageNav(where, step), overview(where)];
  const index = Math.min(Math.max(Number(step) || 0, 0), where.exam.pages.length - 1);
  const page = where.exam.pages[index];
  return [
    bar, pageNav(where, String(index)),
    h('h1', null, `${where.exam.title}: page ${index + 1} of ${where.exam.pages.length}`),
    material(page),
    page.questions.map((q) => questionBlock(where, q, redraw)),
    h('p', { class: 'row' },
      index > 0 && h('button', { type: 'button', onclick: () => go(`${where.address}/${index - 1}`) }, 'Previous page'),
      h('button', { type: 'button', class: 'primary', onclick: () => go(`${where.address}/${index + 1 < where.exam.pages.length ? index + 1 : 'overview'}`) },
        index + 1 < where.exam.pages.length ? 'Next page' : 'To the overview')),
  ];
}
