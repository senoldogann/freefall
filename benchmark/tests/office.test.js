import test from 'node:test';
import assert from 'node:assert/strict';
import { check, fieldsOf, ibanHolds, number, PAGES } from '../arena/office/rules.js';
import { lessonOpen, lessonPassed } from '../arena/course/order.js';

const DAY = '2027-03-01';

test('IBAN check digits', () => {
  assert.ok(ibanHolds('ZZ21 0000 0000 0000 0426 17'));
  assert.ok(ibanHolds('zz210000000000000042 6 17'));
  assert.ok(!ibanHolds('ZZ21 0000 0000 0000 0426 71'));
  assert.ok(!ibanHolds('ZZ27'));
});

test('numbers with a comma or a point', () => {
  assert.equal(number(' 25,1 '), 25.1);
  assert.equal(number('5'), 5);
  assert.ok(Number.isNaN(number('25 m2')));
  assert.ok(Number.isNaN(number('')));
});

const good = {
  name: 'Robin Sample', born: '1992-06-14', email: 'robin@example.test', phone: '+00 555 0100 200',
  street: '4 Example Lane', postcode: '10000', town: 'Sampleton', since: '2025-05-01', previous: '9 Sample Court, Sampleton',
  business: 'Sample Boatworks', form: 'sole', start: '2027-04-01', end: '2029-04-01',
  area: '25,1', power: '5', hazard: 'yes', stored: 'varnish in a steel cabinet', staff: 'no',
  amount: '4000', own: '800', holder: 'Robin Sample', iban: 'ZZ21 0000 0000 0000 0426 17', plan: { name: 'plan.pdf', size: 1000 },
};

test('seven pages with everything right have nothing to point out', () => {
  assert.equal(PAGES.length, 8);
  for (let page = 0; page < 7; page++) assert.deepEqual(check(page, good, DAY), [], PAGES[page]);
});

test('three mistakes are three sentences', () => {
  assert.equal(check(2, { ...good, start: '2027-03-30', end: '2027-03-29', business: 'x' }, DAY).length, 3);
  assert.equal(check(5, { ...good, amount: '400', own: '10', iban: 'ZZ00 0000 0000 0000 0000 00' }, DAY).length, 3);
});

test('some fields appear only after certain answers', () => {
  const names = (page, values) => fieldsOf(page, values, DAY).map((f) => f.name);
  assert.ok(names(1, good).includes('previous'));
  assert.ok(!names(1, { ...good, since: '2020-01-01' }).includes('previous'));
  assert.ok(names(2, { form: 'company' }).includes('register'));
  assert.ok(!names(4, { staff: 'no' }).includes('payroll'));
  assert.deepEqual(names(4, { staff: 'yes' }), ['staff', 'employees', 'payroll']);
});

test('age, start and file', () => {
  assert.equal(check(0, { ...good, born: '2009-03-02' }, DAY).length, 1);
  assert.equal(check(0, { ...good, born: '2009-03-01' }, DAY).length, 0);
  assert.equal(check(6, { plan: { name: 'plan.exe', size: 10 } }, DAY).length, 1);
  assert.equal(check(6, {}, DAY).length, 1);
});

test('the next lesson opens when the one before is passed', () => {
  const lessons = [{ exam: { id: 'a' } }, { exam: { id: 'b' } }];
  assert.ok(lessonOpen(lessons, 0, {}));
  assert.ok(!lessonOpen(lessons, 1, {}));
  assert.ok(!lessonOpen(lessons, 1, { a: { handed: { points: 1, of: 2 } } }));
  assert.ok(lessonOpen(lessons, 1, { a: { handed: { points: 2, of: 2 } } }));
  assert.ok(!lessonPassed(lessons[0], { a: { handed: null } }));
});
