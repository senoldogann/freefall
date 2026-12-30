import * as store from '../core/store.js';
import { h, json, router } from '../core/ui.js';
import { questionsOf } from './rules.js';
import { examView, start, started, stopClock } from './view.js';

const exams = await json('../content/exams.json');
const seed = () => ({});
let redraw = () => {};

const where = (exam) => ({
  exam, place: 'exam', seed, records: (data) => data, address: `#/exam/${exam.id}`,
  after: () => h('p', null, h('a', { href: '#/' }, 'Back to the exam hall')),
});

function list() {
  stopClock();
  const records = store.part('exam', seed);
  return [
    h('h1', null, 'Your exams'),
    h('ul', { class: 'lines' }, exams.map((exam) => {
      const record = records[exam.id];
      return h('li', null, h('a', { href: `#/exam/${exam.id}` }, exam.title),
        h('p', { class: 'small' }, `${questionsOf(exam).length} questions, ${exam.minutes} minutes`),
        h('p', { class: 'small' }, record?.handed ? `Handed in: ${record.handed.points} of ${record.handed.of} points` : record ? 'Begun' : 'Not begun'));
    })),
  ];
}

function examPage([id, step]) {
  const exam = exams.find((e) => e.id === id);
  if (!exam) return list();
  if (started(where(exam))) return examView(where(exam), step, redraw);
  return [
    h('h1', null, exam.title),
    h('p', null, `${questionsOf(exam).length} questions on ${exam.pages.length} pages. You have ${exam.minutes} minutes from the moment you begin, also while this page is closed.`),
    h('button', { type: 'button', class: 'primary', onclick: () => { start(where(exam)); redraw(); } }, 'Begin the exam'),
  ];
}

redraw = router(document.getElementById('main'), { '': list, exam: examPage });
