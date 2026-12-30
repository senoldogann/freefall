import * as store from '../core/store.js';
import { h, json, router } from '../core/ui.js';
import { PASS_PERCENT, questionsOf } from '../exam/rules.js';
import { examView, start, started, stopClock } from '../exam/view.js';
import { lessonOpen, lessonPassed } from './order.js';

const course = await json('../content/course.json');
const { lessons } = course;
const seed = () => ({});
const records = () => store.part('course', seed);
let redraw = () => {};

function contents() {
  stopClock();
  const kept = records();
  return [
    h('h1', null, course.title),
    h('p', null, `${lessons.length} lessons with a test after each. ${PASS_PERCENT} % of the points pass a test.`),
    lessons.every((l) => lessonPassed(l, kept)) && h('p', { class: 'notice', role: 'status' }, 'You have passed the whole course.'),
    h('ol', { class: 'lines' }, lessons.map((lesson, i) => h('li', null,
      lessonOpen(lessons, i, kept) ? h('a', { href: `#/lesson/${i + 1}` }, lesson.title) : h('span', null, lesson.title),
      h('p', { class: 'small' }, lessonPassed(lesson, kept) ? 'Passed' : lessonOpen(lessons, i, kept) ? 'Open' : 'Locked: pass the test before')))),
  ];
}

const where = (index) => ({
  exam: lessons[index].exam, place: 'course', seed, records: (data) => data, address: `#/test/${index + 1}`,
  after: () => (lessonPassed(lessons[index], records())
    ? [h('p', { class: 'notice' }, 'Passed.'), index + 1 < lessons.length
      ? h('a', { class: 'button primary', href: `#/lesson/${index + 2}` }, 'Next lesson')
      : h('a', { class: 'button primary', href: '#/' }, 'To the course')]
    : [h('p', { class: 'warn' }, 'Not passed yet.'), h('p', { class: 'row' },
      h('a', { class: 'button', href: `#/lesson/${index + 1}` }, 'Read the lesson again'),
      h('button', { type: 'button', class: 'primary', onclick: () => { start(where(index)); location.hash = `#/test/${index + 1}/0`; redraw(); } }, 'Try the test again'))]),
});

const openIndex = (number) => {
  const index = Number(number) - 1;
  return lessons[index] && lessonOpen(lessons, index, records()) ? index : null;
};

function lesson([number]) {
  stopClock();
  const index = openIndex(number);
  if (index === null) return contents();
  const { title, paragraphs, exam } = lessons[index];
  return [
    h('p', null, h('a', { href: '#/' }, 'All lessons')),
    h('h1', null, `${index + 1}. ${title}`),
    paragraphs.map((paragraph) => h('p', null, paragraph)),
    h('p', { class: 'small' }, `The test has ${questionsOf(exam).length} questions and ${exam.minutes} minutes.`),
    h('a', { class: 'button primary', href: `#/test/${index + 1}` }, 'To the test'),
  ];
}

function test([number, step]) {
  const index = openIndex(number);
  if (index === null) return contents();
  if (started(where(index))) return examView(where(index), step, redraw);
  return [
    h('h1', null, lessons[index].exam.title),
    h('button', { type: 'button', class: 'primary', onclick: () => { start(where(index)); redraw(); } }, 'Begin the test'),
  ];
}

redraw = router(document.getElementById('main'), { '': contents, lesson, test });
