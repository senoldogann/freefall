// Northline's timetable and what it reckons. A day's connections come from a rule, so they are always the same.
import { between, hashOf } from '../core/random.js';
import { addDays, daysBetween, minutesFrom, weekday } from '../core/time.js';

// name and kilometre along the line
export const STATIONS = [
  ['Aldmere Central', 0], ['Brackwell', 38], ['Cold Harbour Quay', 74], ['Dunstow', 121], ['Elmsworth', 156],
  ['Fallowby Junction', 210], ['Gritstone', 248], ['Highmarsh', 305], ['Innisford', 362], ['Juniper Cross', 430],
];
const kilometre = (name) => STATIONS.find(([station]) => station === name)[1];

export const PER_DAY = 40;
export const SEAT_PRICE = 300;
export const BAG_PRICE = 900;
export const BIKE_PRICE = 700;

// the stations between two, in the order of travelling
const stationsBetween = (from, to) => {
  const a = STATIONS.findIndex(([n]) => n === from), b = STATIONS.findIndex(([n]) => n === to);
  const inner = STATIONS.slice(Math.min(a, b) + 1, Math.max(a, b)).map(([n]) => n);
  return a < b ? inner : inner.reverse();
};

export function connection(from, to, date, index) {
  const key = `${from}|${to}|${date}|${index}`;
  const distance = Math.abs(kilometre(to) - kilometre(from));
  const inner = stationsBetween(from, to);
  const changes = Math.min(inner.length, [0, 0, 0, 1, 1, 2][hashOf(`${key} changes`) % 6]);
  const departure = 300 + index * 27 + between(0, 8, `${key} leaves`);
  const stops = inner.length ? [...new Set(Array.from({ length: changes }, (_, i) => Math.floor(((i + 1) * inner.length) / (changes + 1))))] : [];
  const points = [from, ...stops.map((i) => inner[i]), to];
  let time = departure;
  const legs = points.slice(1).map((end, i) => {
    const start = points[i];
    if (i > 0) time += between(5, 24, `${key} waits ${i}`);
    const takes = Math.round(Math.abs(kilometre(end) - kilometre(start)) / 1.6) + between(2, 12, `${key} runs ${i}`);
    const leg = { from: start, to: end, departure: time, arrival: time + takes, train: `NL ${1000 + (hashOf(`${key} train ${i}`) % 900)}` };
    time += takes;
    return leg;
  });
  return {
    id: `${date}.${STATIONS.findIndex(([n]) => n === from)}.${STATIONS.findIndex(([n]) => n === to)}.${index}`,
    from, to, date, departure, arrival: time, legs, changes: legs.length - 1, distance,
    bikes: hashOf(`${key} bikes`) % 3 !== 0,
    soldOut: hashOf(`${key} full`) % 11 === 0 ? 'second' : null,
  };
}

export const connections = (from, to, date) => Array.from({ length: PER_DAY }, (_, i) => connection(from, to, date, i));

export function connectionById(id) {
  const [date, from, to, index] = id.split('.');
  return connection(STATIONS[from][0], STATIONS[to][0], date, Number(index));
}

export const gone = (trip, today, minutes) => minutesFrom(today, trip.date, trip.departure) <= minutes;

export const FARES = {
  saver: { name: 'Saver', extra: 0, text: 'No refund. Change until the day before, for €10.00.' },
  standard: { name: 'Standard', extra: 600, text: 'Change until 2 hours before, for €5.00. Cancel until 24 hours before, for €8.00.' },
  flex: { name: 'Flex', extra: 1800, text: 'Change free until departure. Cancel free until 1 hour before.' },
};
export const CLASSES = { second: '2nd class', first: '1st class' };

// one traveller, one way
export function price(trip, travel, fare, today) {
  const ahead = daysBetween(today, trip.date);
  const peak = weekday(trip.date) % 6 !== 0 && ((trip.departure >= 420 && trip.departure < 540) || (trip.departure >= 960 && trip.departure < 1110));
  let cents = 500 + trip.distance * 14;
  if (peak) cents = cents * 1.25;
  if (ahead > 14) cents = cents * 0.8;
  else if (ahead < 3) cents = cents * 1.3;
  if (travel === 'first') cents = cents * 1.6;
  return Math.round(cents / 10) * 10 + FARES[fare].extra;
}

// seats are free in first class
export function total({ trip, travel, fare, travellers, seats, bags, bikes }, today) {
  const tickets = price(trip, travel, fare, today) * travellers;
  const seating = travel === 'first' ? 0 : seats * SEAT_PRICE;
  const luggage = bags * BAG_PRICE + bikes * BIKE_PRICE;
  return { tickets, seating, luggage, total: tickets + seating + luggage };
}

const TERMS = {
  saver: { change: { fee: 1000 }, cancel: null },
  standard: { change: { fee: 500, before: 120 }, cancel: { fee: 800, before: 1440 } },
  flex: { change: { fee: 0, before: 0 }, cancel: { fee: 0, before: 60 } },
};

const minutesLeft = (trip, today, minutes) => minutesFrom(today, trip.date, trip.departure) - minutes;

// May this journey still be changed, and what does the change cost before the difference in price?
export function changeRule(journey, today, minutes) {
  const term = TERMS[journey.fare].change;
  if (journey.cancelled) return { allowed: false, why: 'It is cancelled.' };
  if (journey.fare === 'saver') {
    return today < journey.trip.date ? { allowed: true, fee: term.fee } : { allowed: false, why: 'A Saver can be changed until the day before.' };
  }
  const left = minutesLeft(journey.trip, today, minutes);
  return left > 0 && left >= term.before ? { allowed: true, fee: term.fee } : { allowed: false, why: 'It is too late to change.' };
}

export function cancelRule(journey, today, minutes) {
  const term = TERMS[journey.fare].cancel;
  if (journey.cancelled) return { allowed: false, why: 'It is cancelled.' };
  if (!term) return { allowed: false, why: 'A Saver is not refunded.' };
  return minutesLeft(journey.trip, today, minutes) >= term.before
    ? { allowed: true, fee: term.fee, refund: Math.max(journey.paid - term.fee, 0) }
    : { allowed: false, why: 'It is too late to cancel.' };
}

// What a change costs: the fee, and the new price against what was paid. A Saver gets nothing back.
export function changeCost(journey, trip, today) {
  // reserved seats and, on a train without room for them, bicycles do not go along
  const now = total({ ...journey, trip, travellers: journey.travellers.length, seats: 0, bikes: trip.bikes ? journey.bikes : 0 }, today).total;
  const difference = now - journey.paid;
  const counted = journey.fare === 'saver' ? Math.max(difference, 0) : difference;
  return { newPrice: now, pay: TERMS[journey.fare].change.fee + counted, paidAfter: journey.paid + counted };
}

export const CARRIAGES = { second: [3, 4, 5], first: [1] };
export const QUIET = 5;
export const ROWS = 12;

export function seats(trip, carriage) {
  return Array.from({ length: ROWS }, (_, row) => ['A', 'B', 'C', 'D'].map((letter) => ({
    number: `${row + 1}${letter}`,
    where: letter === 'A' || letter === 'D' ? 'window' : 'aisle',
    facing: row < 6 ? 'forward' : 'backward',
    table: row === 5 || row === 6,
    taken: hashOf(`${trip.id} ${carriage} ${row}${letter}`) % 5 < 2,
  }))).flat();
}

export const seedJourneys = (today) => [
  ['NL-7KQ2M', addDays(today, 5), 'standard', 3, 0, 12],
  ['NL-3HD9P', addDays(today, 12), 'saver', 0, 6, 20],
].map(([reference, date, fare, from, to, index]) => {
  const trip = connection(STATIONS[from][0], STATIONS[to][0], date, index);
  return {
    reference, trip, travel: 'second', fare, travellers: ['Robin Sample'], seats: [], carriage: null, bags: 0, bikes: 0,
    paid: price(trip, 'second', fare, addDays(today, -7)), cancelled: false,
  };
});
