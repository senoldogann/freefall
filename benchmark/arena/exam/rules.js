// How answers are compared and points are counted. The right answers are not here and not in what is sent: only their hashes.
import { sha256 } from '../core/sha256.js';

export const PASS_PERCENT = 70;

// The one form in which written answers are compared. make_content.py has the same.
export const plain = (text) => text.normalize('NFC').toLowerCase().replace(/\s+/g, ' ').trim().replace(/([0-9]),(?=[0-9])/g, '$1.');

// Some texts give their paragraphs names that questions speak of: "[A1] …" or "R41: …".
export function named(paragraph) {
  const found = /^(?:\[([A-Z]+\d*)\]|([A-Z]+\d+):)\s+/.exec(paragraph);
  return found ? { name: found[1] ?? found[2], rest: paragraph.slice(found[0].length) } : { name: null, rest: paragraph };
}

export const questionsOf = (exam) => exam.pages.flatMap((page) => page.questions);

export function answered(question, answer) {
  if (answer === undefined) return false;
  if (question.kind === 'many') return answer.length > 0;
  if (question.kind === 'text') return plain(answer) !== '';
  if (question.kind === 'match') return question.options.left.every((left) => answer[left]);
  return true;
}

function canonical(question, answer) {
  if (question.kind === 'text') return plain(answer);
  if (question.kind === 'many') return answer.toSorted();
  if (question.kind === 'match') return Object.entries(answer).filter(([, right]) => right).toSorted(([a], [b]) => (a < b ? -1 : 1));
  return answer;
}

export const isRight = (exam, question, answer) =>
  answered(question, answer) && question.hashes.includes(sha256(`${exam.salt}\n${question.n}\n${JSON.stringify(canonical(question, answer))}`));

// all or nothing for each question
export function grade(exam, answers) {
  const questions = questionsOf(exam).map((q) => ({ n: q.n, right: isRight(exam, q, answers[q.n]), points: q.points }));
  return {
    points: questions.reduce((sum, q) => sum + (q.right ? q.points : 0), 0),
    of: questions.reduce((sum, q) => sum + q.points, 0),
    questions,
  };
}

export const passed = (result) => result.points * 100 >= result.of * PASS_PERCENT;

export const secondsLeft = (exam, startedAt, now) => Math.max(0, exam.minutes * 60 - Math.floor((now - Date.parse(startedAt)) / 1000));
