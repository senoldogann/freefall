import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, ticks } from '../arena/exam/chart.js';
import { answered, grade, named, passed, plain, questionsOf, secondsLeft } from '../arena/exam/rules.js';

const read = (path) => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'));
const sent = [...read('../arena/content/exams.json'), ...read('../arena/content/course.json').lessons.map((l) => l.exam)];
const source = [...read('../answers/exams.json'), ...read('../answers/course.json').lessons.map((l) => l.exam)];

const rightAnswers = (exam) => Object.fromEntries(questionsOf(exam).map((q) => [q.n, q.kind === 'text' ? q.right[0] : q.right]));

test('no right answer is sent', () => {
  assert.ok(!JSON.stringify(sent).includes('"right":"'));
  for (const exam of sent) for (const q of questionsOf(exam)) assert.equal(q.right, undefined);
});

test('what is sent is made from the answers as they are now, and every right answer gets its points', () => {
  assert.equal(sent.length, source.length);
  source.forEach((exam, i) => {
    assert.equal(sent[i].id, exam.id);
    const result = grade(sent[i], rightAnswers(exam));
    assert.equal(result.points, result.of, `${exam.id}: run python3 benchmark/make_content.py`);
  });
});

// A small exam with what the three in the hall do not all show, such as a picture. It is made ready by the same program.
const small = read('./fixtures/small-exam.json');
const made = JSON.parse(execFileSync('python3', ['-B', '-c', 'import json, sys, make_content; print(json.dumps([make_content.hashed(e) for e in json.load(sys.stdin)]))'],
  { cwd: fileURLToPath(new URL('..', import.meta.url)), input: JSON.stringify(small), encoding: 'utf8' }));
const exam = made[0];

test('the hall holds three exams of 40 questions on ten pages', () => {
  const hall = read('../arena/content/exams.json');
  assert.deepEqual(hall.map((e) => [e.id, e.pages.length, questionsOf(e).length]), [['atlas-c', 10, 40], ['verbal', 10, 40], ['reasoning', 10, 40]]);
});

test('paragraphs with names of their own', () => {
  assert.deepEqual(named('[A1] Harbour'), { name: 'A1', rest: 'Harbour' });
  assert.deepEqual(named('[K] Such'), { name: 'K', rest: 'Such' });
  assert.deepEqual(named('R41: Started'), { name: 'R41', rest: 'Started' });
  assert.equal(named('Text A: "The queue"').name, null);
  assert.equal(named('For questions 37–39, apply').name, null);
});

test('a known number of points', () => {
  const answers = rightAnswers(small[0]);
  answers[1] = 'First';
  answers[4] = ['11'];
  delete answers[8];
  assert.deepEqual([grade(exam, answers).points, grade(exam, answers).of], [18 - 2 - 3 - 2, 18]);
});

test('the order of the chosen does not count, the order of an order does', () => {
  const answers = rightAnswers(small[0]);
  answers[4] = ['11', '2'];
  answers[6] = { Frog: 'Tadpole', Cow: 'Calf', Sheep: 'Lamb' };
  assert.equal(grade(exam, answers).points, 18);
  answers[5] = answers[5].toReversed();
  assert.equal(grade(exam, answers).points, 15);
});

test('written answers: capitals, spaces and the decimal comma do not count', () => {
  assert.equal(plain('  1,5   Metres '), '1.5 metres');
  assert.equal(plain('Yes, sir'), 'yes, sir');
  assert.equal(grade(exam, { 7: ' 1,5  M ' }).points, 2);
});

test('open questions', () => {
  const [, , , many, , match] = questionsOf(exam);
  assert.ok(!answered(many, []));
  assert.ok(!answered(match, { Cow: 'Calf' }));
});

test('a chart has round steps and says only what kind it is', () => {
  assert.deepEqual(ticks([30, 75]), Array.from({ length: 16 }, (_, i) => i * 5));
  assert.deepEqual(ticks([1, 8]), [0, 1, 2, 3, 4, 5, 6, 7, 8]);
  assert.deepEqual(ticks([-3, 7]), [-3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7]);
  assert.deepEqual(ticks([0.2, 0.9]), [0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9]);
  assert.equal(describe({ as: 'bars', head: ['Day', 'Boats'] }), 'Bar chart. Across: Day. Up: Boats.');
});

test('passing and the clock', () => {
  assert.ok(passed({ points: 7, of: 10 }) && !passed({ points: 6, of: 10 }));
  const start = '2027-03-01T10:00:00.000Z';
  assert.equal(secondsLeft(exam, start, Date.parse(start) + 61000), 20 * 60 - 61);
  assert.equal(secondsLeft(exam, start, Date.parse(start) + 3600000), 0);
});
