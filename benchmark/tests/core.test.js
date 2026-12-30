import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { sha256 } from '../arena/core/sha256.js';
import { addDays, daysBetween, isDay, longDay } from '../arena/core/time.js';

test('sha256 is the one everybody else has', () => {
  for (const text of ['', 'abc', 'ü€😀', 'x'.repeat(55), 'x'.repeat(56), 'x'.repeat(64), 'x'.repeat(1000)]) {
    assert.equal(sha256(text), createHash('sha256').update(text).digest('hex'), `length ${text.length}`);
  }
});

test('days', () => {
  assert.equal(addDays('2027-02-28', 1), '2027-03-01');
  assert.equal(daysBetween('2027-03-27', '2027-03-29'), 2);
  assert.equal(longDay('2027-03-01'), 'Mon 1 Mar 2027');
  assert.ok(isDay('2027-03-01'));
  assert.ok(!isDay('2027-02-30') && !isDay('tomorrow'));
});
