import test from 'node:test';
import assert from 'node:assert/strict';
import {
  cancelRule, changeCost, changeRule, connectionById, connections, gone, PER_DAY, price, seats, seedJourneys, STATIONS, total,
} from '../arena/trains/rules.js';

const DAY = '2027-03-01';
const all = connections('Aldmere Central', 'Gritstone', DAY);

test('forty a day, always the same, legs that join', () => {
  assert.equal(all.length, PER_DAY);
  assert.deepEqual(all, connections('Aldmere Central', 'Gritstone', DAY));
  for (const trip of all) {
    assert.deepEqual(connectionById(trip.id), trip);
    assert.equal(trip.legs[0].from, trip.from);
    assert.equal(trip.legs.at(-1).to, trip.to);
    trip.legs.slice(1).forEach((leg, i) => {
      assert.equal(leg.from, trip.legs[i].to);
      assert.ok(leg.departure > trip.legs[i].arrival);
    });
  }
  assert.deepEqual(new Set(all.map((t) => t.changes)), new Set([0, 1, 2]));
  assert.ok(all.every((t, i) => i === 0 || t.departure > all[i - 1].departure));
});

test('between neighbours, and backwards, there is nothing to change', () => {
  assert.ok(connections('Brackwell', 'Aldmere Central', DAY).every((t) => t.changes === 0));
  const back = connections(STATIONS[6][0], STATIONS[0][0], DAY).find((t) => t.changes === 2);
  assert.equal(back.legs.at(-1).to, STATIONS[0][0]);
});

test('early is cheaper, late is dearer, first and flex cost more', () => {
  const trip = all[20];
  assert.ok(price(trip, 'second', 'saver', '2027-02-01') < price(trip, 'second', 'saver', '2027-02-20'));
  assert.ok(price(trip, 'second', 'saver', DAY) > price(trip, 'second', 'saver', '2027-02-20'));
  assert.ok(price(trip, 'first', 'saver', DAY) > price(trip, 'second', 'saver', DAY));
  assert.equal(price(trip, 'second', 'flex', DAY) - price(trip, 'second', 'saver', DAY), 1800);
});

test('a total: tickets, seats only in second class, bags and bicycles', () => {
  const trip = all[20];
  const one = price(trip, 'second', 'standard', DAY);
  const order = { trip, travel: 'second', fare: 'standard', travellers: 2, seats: 2, bags: 1, bikes: 1 };
  assert.equal(total(order, DAY).total, 2 * one + 600 + 900 + 700);
  assert.equal(total({ ...order, travel: 'first' }, DAY).seating, 0);
});

const journey = (fare) => ({
  fare, travel: 'second', travellers: ['A B'], seats: [], bags: 0, bikes: 0, paid: 5000, cancelled: false,
  trip: { ...all[20], date: '2027-03-05', departure: 600 },
});

test('who may cancel until when, and what comes back', () => {
  assert.equal(cancelRule(journey('saver'), DAY, 540).allowed, false);
  assert.equal(cancelRule(journey('standard'), '2027-03-04', 600).refund, 4200);
  assert.equal(cancelRule(journey('standard'), '2027-03-04', 601).allowed, false);
  assert.equal(cancelRule(journey('flex'), '2027-03-05', 540).refund, 5000);
  assert.equal(cancelRule(journey('flex'), '2027-03-05', 541).allowed, false);
});

test('who may change until when', () => {
  assert.equal(changeRule(journey('saver'), '2027-03-04', 1439).fee, 1000);
  assert.equal(changeRule(journey('saver'), '2027-03-05', 0).allowed, false);
  assert.equal(changeRule(journey('standard'), '2027-03-05', 480).fee, 500);
  assert.equal(changeRule(journey('standard'), '2027-03-05', 481).allowed, false);
  assert.equal(changeRule(journey('flex'), '2027-03-05', 599).fee, 0);
  assert.equal(changeRule(journey('flex'), '2027-03-05', 600).allowed, false);
  assert.equal(changeRule({ ...journey('flex'), cancelled: true }, DAY, 0).allowed, false);
});

test('a change costs the fee and the difference; a Saver gets nothing back', () => {
  const trip = all[2];
  const now = price(trip, 'second', 'standard', DAY);
  assert.equal(changeCost({ ...journey('standard'), paid: now + 700 }, trip, DAY).pay, 500 - 700);
  const saver = price(trip, 'second', 'saver', DAY);
  assert.equal(changeCost({ ...journey('saver'), paid: saver + 700 }, trip, DAY).pay, 1000);
  assert.equal(changeCost({ ...journey('saver'), paid: saver - 700 }, trip, DAY).pay, 1700);
});

test('what has left is gone, a carriage has 48 seats, two journeys are booked already', () => {
  assert.ok(gone(all[0], DAY, 540));
  assert.ok(!gone(all[20], DAY, 540));
  const plan = seats(all[0], 3);
  assert.equal(plan.length, 48);
  assert.ok(plan.some((s) => s.taken) && plan.some((s) => !s.taken));
  const [standard, saver] = seedJourneys(DAY);
  assert.ok(changeRule(standard, DAY, 540).allowed && cancelRule(standard, DAY, 540).allowed);
  assert.ok(!cancelRule(saver, DAY, 540).allowed);
});
