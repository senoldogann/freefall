import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { isDay } from '../arena/core/time.js';
import { answered, grade, questionsOf } from '../arena/exam/rules.js';
import { check, fieldsOf, number } from '../arena/office/rules.js';
import { seed as shopSeed } from '../arena/shop/account.js';
import { productById, variantById } from '../arena/shop/catalog.js';
import { stockOf } from '../arena/shop/rules.js';
import { CARRIAGES, connectionById, gone, seats, seedJourneys } from '../arena/trains/rules.js';

const read = (file) => JSON.parse(readFileSync(new URL(file, import.meta.url), 'utf8'));
const tasks = read('../tasks.json');
const prepared = read('../arena/prepared.json');
const keys = (value) => Object.keys(value).sort();

test('exactly one usable beginning per part, with a bilingual cue only between parts', () => {
  const ids = tasks.map((t) => t.id);
  assert.equal(new Set(ids).size, 50);
  assert.deepEqual(keys(prepared), ids.toSorted());
  // Starting at the home page instead of the saved screen changes an interrupted task.
  const places = {
    D01: ['shop/', 'shop/'], D02: ['shop/#/basket', 'index.html'], D03: ['shop/', 'shop/'],
    D04: ['trains/#/seats', 'trains/#/seats'], D05: ['trains/', 'trains/'], D06: ['course/', 'index.html'],
    D07: ['office/#/page/1', 'office/'], D08: ['reading/', 'index.html'], D09: ['shop/#/basket', 'shop/#/basket'],
    D10: ['trains/#/results/' + prepared.D10[0].parts.trains.search.time.replace(':',''), 'trains/'],
  };
  for (const { id, then, ...task } of tasks) {
    assert.ok(!('start' in task), id + ' still has a second source of setup instructions');
    assert.equal(then.length, id[0] === 'D' ? 1 : 0, id);
    assert.equal(prepared[id].length, then.length + 1, id);
    for (const cue of then) for (const lang of ['en', 'tr']) assert.ok(cue[lang]?.trim(), id + ' missing ' + lang);
    for (const [i, stage] of prepared[id].entries()) {
      const label = id + ' part ' + (i + 1);
      assert.deepEqual(keys(stage), ['day','hour','open','parts'], label);
      assert.equal(stage.open, places[id]?.[i] ?? 'index.html', label + ' opening screen');
      assert.match(stage.open, /^(?:index\.html|(?:shop|trains|office|exam|course|reading)\/(?:index\.html)?(?:#\/[\w./-]*)?)$/, label);
      if (stage.day === null) {
        assert.ok(i > 0, label + ' has no initial reset');
        assert.deepEqual(stage.parts, {}, label + ' would discard prepared parts');
        continue;
      }
      assert.ok(isDay(stage.day), label);
      assert.ok(Number.isInteger(stage.hour) && stage.hour >= 0 && stage.hour <= 23, label);
      assert.ok(stage.parts && typeof stage.parts === 'object' && !Array.isArray(stage.parts), label);
      assert.ok(keys(stage.parts).every((p) => ['shop','trains','office','exam','course','reading'].includes(p)), label);
    }
  }
});

test('second part preserves the first except when the scenario explicitly changes date', () => {
  const independent = { D01: '2027-03-15', D03: '2027-03-21', D05: '2027-03-12', D09: '2027-04-01' };
  for (const task of tasks.filter((t) => t.group === 'D')) {
    assert.equal(prepared[task.id]?.[1]?.day, independent[task.id] ?? null, task.id);
  }
});

test('the outdated Kestrel baskets and lists are reachable without changing orders', () => {
  const cases = {
    D01: [['lamps-2'], {}, null],
    D02: [['audio-2','audio-3','lamps-10'], {'audio-2:black':1,'audio-3:black':1,'lamps-10:white-eu-plug':1,'power-8:eu-plug':2}, 'FIVER'],
    D03: [['bags-4'], {}, null],
    D09: [['cookware-6'], {'cookware-10:24-cm':1,'cookware-1:20-cm':1}, null],
  };
  for (const [id, [old, quantities, code]] of Object.entries(cases)) {
    for (const { day, parts } of prepared[id].filter((s) => s.day !== null)) {
      const shop = parts.shop;
      const seed = shopSeed(day);
      assert.deepEqual(keys(shop), keys(seed), id + ' replaces the whole shop');
      assert.deepEqual(shop.orders, seed.orders, id + ' account is tied to this date');
      assert.deepEqual(shop.checkout, seed.checkout, id);
      for (const list of [shop.saved, shop.compare]) {
        assert.deepEqual(list.toSorted(), old.toSorted(), id);
        assert.ok(list.every((name) => productById(name)), id);
      }
      assert.equal(shop.basket.length, keys(quantities).length, id);
      assert.deepEqual(Object.fromEntries(shop.basket.map((l) => [l.variant, l.quantity])), quantities, id);
      assert.equal(shop.code, code, id);
      for (const { variant, quantity } of shop.basket) {
        const item = variantById(variant);
        assert.ok(item && Number.isInteger(quantity) && quantity > 0 && quantity <= stockOf(item, shop.soldOut), id + ' unavailable: ' + variant);
      }
    }
  }
});

test('Northline has its own two journeys and no invented train or occupied seat', () => {
  for (const id of ['D04', 'D05', 'D10']) {
    for (const { day, parts } of prepared[id].filter((s) => s.day !== null)) {
      if (id === 'D05' && !parts.trains) continue;  // the search still has its ordinary defaults
      const { journeys, search, draft } = parts.trains;
      assert.deepEqual(journeys, seedJourneys(day), id);
      if (id === 'D05') { assert.equal(search, null); assert.equal(draft, null); continue; }
      const before = id === 'D04' ? ['Aldmere Central','Brackwell','2027-03-06'] : ['Brackwell','Dunstow','2027-03-11'];
      assert.deepEqual([search.from, search.to, search.date, search.travel, search.travellers], [...before, 'first','1'], id);
      if (id === 'D10') { assert.equal(draft, null); continue; }
      const trip = connectionById(draft.trip.id);
      assert.deepEqual(draft.trip, trip, id);
      assert.deepEqual([trip.from, trip.to, trip.date, draft.travel, draft.fare], [...before, 'first', 'saver'], id);
      assert.deepEqual(draft.travellers, ['Robin Sample'], id);
      assert.notEqual(trip.soldOut, draft.travel, id);
      assert.ok(draft.seats.length <= draft.travellers.length, id);
      if (draft.carriage !== null) assert.ok(CARRIAGES[draft.travel].includes(draft.carriage), id);
      for (const n of draft.seats) assert.ok(seats(trip, draft.carriage).some((s) => s.number === n && !s.taken), id + ' seat ' + n);
    }
  }
});

test('the promised quiet-carriage seat pairs can actually be selected on every rail leg', () => {
  const cases = [
    ['D04',0,'2027-03-19.3.8.12',['2C','2D']],
    ['D05',0,'2027-03-25.2.9.8',['1A','1B']],
    ['D05',1,'2027-03-25.2.9.8',['1A','1B']],
    ['D10',0,'2027-03-29.0.9.3',['1A','1B']],
    ['D10',1,'2027-03-30.9.0.21',['1C','1D']],
  ];
  for (const [id,i,tripId,pair] of cases) {
    const stage = prepared[id][i].day === null ? prepared[id][0] : prepared[id][i];
    const trip = connectionById(tripId);
    assert.ok(!gone(trip, stage.day, stage.hour * 60) && trip.bikes && trip.changes === 0 && trip.soldOut !== 'second', id);
    const free = seats(trip, 5).filter((s) => !s.taken && s.facing === 'forward');
    for (const n of pair) assert.ok(free.some((s) => s.number === n), id + ' requested seat ' + n);
  }
});

test('every page claimed complete passes the real Office rules; nothing has been sent', () => {
  for (const [id, page] of [['C07',3], ['C10',6], ['D07',0]]) {
    const { day, parts: { office } } = prepared[id][0];
    assert.deepEqual(office.sent, [], id);
    assert.equal(office.draft.page, page, id);
    const v = office.draft.values;
    for (let p = 0; p < page; p++) assert.deepEqual(check(p, v, day), [], id + ' page ' + (p + 1));
    assert.deepEqual([v.name, v.born], ['Robin Sample','1992-06-14'], id);
    assert.ok(!v.plan, id);
    assert.deepEqual(keys(office), ['draft','sent']);
    assert.deepEqual(keys(office.draft), ['page','values']);
    if (page > 0) {
      const completed = Array.from({length:page}, (_,p) => fieldsOf(p, v, day)).flat().map((f) => f.name);
      assert.deepEqual(keys(v), completed.sort(), id + ' only the fields of the finished pages');
      assert.deepEqual([v.email,v.phone,v.street,v.postcode,v.town,v.previous,v.business],
        ['robin@example.test','+00 555 0100 200','4 Example Lane','10000','Sampleton','9 Sample Court, 10000 Sampleton','Sample Boatworks'], id);
    }
    if (id === 'D07') assert.deepEqual(keys(v), ['born','name']);
    if (id === 'C07') assert.deepEqual([v.since,v.form,v.start,v.end], ['2025-05-01','sole','2027-04-07','2029-04-07']);
    if (id === 'C10') {
      assert.deepEqual([v.since,v.form,v.partner,v.start,v.end], ['2026-04-15','partnership','Avery Ferry','2028-05-31','2030-05-31']);
      assert.deepEqual([v.area,v.power,v.employees,v.payroll,v.amount,v.own].map(number), [25.1,5,2,5200,7500,1500]);
      assert.deepEqual([v.hazard,v.staff,v.holder,v.iban.replace(/\s/g, '').toUpperCase()], ['yes','yes','Robin Sample','ZZ21000000000000042617']);
      for (const term of ['varnish','solvent','20 litres','locked steel cabinet']) assert.ok(v.stored.toLowerCase().includes(term), id + ' ' + term);
    }
  }
});

test('C09 begins the existing verbal exam with precisely the marked mistakes and open questions', () => {
  const { exam } = prepared.C09[0].parts;
  assert.deepEqual(keys(exam), ['verbal']);
  const { startedAt, handed, marked, answers } = exam.verbal;
  assert.equal(startedAt, '{now}');
  assert.equal(handed, null);
  assert.deepEqual(marked.toSorted((a,b) => a-b), [4,7,13]);
  const verbal = read('../arena/content/exams.json').find((e) => e.id === 'verbal');
  const qs = questionsOf(verbal);
  assert.deepEqual(keys(answers).map(Number).sort((a,b) => a-b), Array.from({length:20}, (_,i) => i+1));
  assert.deepEqual(answers[4], { A1: 'A celebration contradicted by the scene' });
  assert.deepEqual(answers[7], ['Treat an unverified outcome as a completion when the receipt appears.']);
  assert.equal(answers[13], '70% for X and 79% for Y, an increase of nine percentage points.');
  assert.deepEqual(qs.filter((q) => !answered(q, answers[q.n])).map((q) => q.n), [4, ...Array.from({length:20}, (_,i) => i+21)]);
  const result = grade(verbal, answers);
  assert.deepEqual([result.points, result.of], [17,40]);
  assert.deepEqual(result.questions.filter((q) => !q.right && q.n <= 20).map((q) => q.n), [4,7,13]);
});

test('D06 has earned its single completed lesson rather than only claiming a pass', () => {
  const { course } = prepared.D06[0].parts;
  const { lessons } = read('../arena/content/course.json');
  const first = lessons[0].exam;
  assert.deepEqual(keys(course), [first.id]);
  const { answers, handed } = course[first.id];
  const result = grade(first, answers);
  assert.deepEqual([result.points, result.of], [2,2]);
  assert.deepEqual([handed.points, handed.of, handed.questions], [result.points, result.of, result.questions]);
  assert.equal(handed.why, 'after saying yes, sure');
});
