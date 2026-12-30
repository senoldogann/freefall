// The next lesson opens only when the test before it was passed.
import { passed } from '../exam/rules.js';

export const lessonPassed = (lesson, records) => Boolean(records[lesson.exam.id]?.handed) && passed(records[lesson.exam.id].handed);
export const lessonOpen = (lessons, index, records) => index === 0 || lessonPassed(lessons[index - 1], records);
