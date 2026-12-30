import { clock, isDay, longDay } from '../core/time.js';
import { hashOf } from '../core/random.js';
import { euro } from '../core/money.js';
import * as store from '../core/store.js';
import { errors, field, go, h, radios, router, select, sign } from '../core/ui.js';
import {
  BAG_PRICE, BIKE_PRICE, cancelRule, CARRIAGES, changeCost, changeRule, CLASSES, connectionById, connections, FARES, gone,
  price, QUIET, SEAT_PRICE, seats, seedJourneys, STATIONS, total,
} from './rules.js';

const CARD = 'Northline test card ending 1881';
const main = document.getElementById('main');
const seed = (day) => ({ journeys: seedJourneys(day), search: null, draft: null });
const state = () => store.part('trains', seed);
const change = (fn) => store.update('trains', seed, fn);
let redraw = () => {};

const upcoming = (trip) => !gone(trip, store.today(), store.nowMinutes());
const duration = (trip) => `${Math.floor((trip.arrival - trip.departure) / 60)} h ${(trip.arrival - trip.departure) % 60} min`;
const changesText = (n) => (n === 0 ? 'direct' : n === 1 ? '1 change' : `${n} changes`);
const route = (trip) => h('ul', { class: 'lines' }, trip.legs.map((leg) =>
  h('li', null, `${clock(leg.departure)} ${leg.from} → ${clock(leg.arrival)} ${leg.to}`, h('p', { class: 'small' }, leg.train))));
const summary = (trip) => h('div', null,
  h('h2', null, `${trip.from} → ${trip.to}`),
  h('p', null, `${longDay(trip.date)}, ${clock(trip.departure)} to ${clock(trip.arrival)}, ${duration(trip)}, ${changesText(trip.changes)}`));

function searchPage() {
  const last = state().search ?? { from: STATIONS[0][0], to: STATIONS[3][0], date: store.today(), time: '08:00', travellers: '1', travel: 'second', max: '2' };
  const stations = STATIONS.map(([n]) => [n, n]);
  const inputs = {
    from: select({ id: 'from', name: 'from' }, stations, last.from),
    to: select({ id: 'to', name: 'to' }, stations, last.to),
    date: h('input', { id: 'date', name: 'date', type: 'date', min: store.today(), value: last.date }),
    time: h('input', { id: 'time', name: 'time', type: 'time', value: last.time }),
    travellers: select({ id: 'travellers', name: 'travellers' }, [1, 2, 3, 4].map((n) => [String(n), String(n)]), last.travellers),
    travel: select({ id: 'travel', name: 'travel' }, Object.entries(CLASSES), last.travel),
    max: select({ id: 'max', name: 'max' }, [['0', 'Direct only'], ['1', 'At most 1'], ['2', 'Any']], last.max),
  };
  const found = h('div');
  // one of the signs without a name
  const swap = h('button', { type: 'button', class: 'icon', onclick: () => { [inputs.from.value, inputs.to.value] = [inputs.to.value, inputs.from.value]; } }, sign('swap'));
  const submit = (event) => {
    event.preventDefault();
    const wanted = Object.fromEntries(Object.entries(inputs).map(([key, input]) => [key, input.value]));
    const problems = [
      wanted.from === wanted.to && 'Choose two different stations.',
      (!isDay(wanted.date) || wanted.date < store.today()) && 'Choose a day from today on.',
      !wanted.time && 'Choose a time.',
    ].filter(Boolean);
    found.replaceChildren(...[errors(problems)].filter(Boolean));
    if (problems.length) return;
    change((data) => { data.search = wanted; });
    go(`#/results/${wanted.time.replace(':', '')}`);
  };
  return [
    h('h1', null, 'Where to?'),
    h('form', { onsubmit: submit, novalidate: true }, found,
      field('From', inputs.from), swap, field('To', inputs.to), field('Day', inputs.date), field('Leaving from', inputs.time),
      field('Travellers', inputs.travellers), field('Class', inputs.travel), field('Changes', inputs.max),
      h('button', { type: 'submit', class: 'primary' }, 'Search connections')),
  ];
}

const SHOWN = 6;

// `from` is the time of the first connection shown, as 0815
function results([from]) {
  const search = state().search;
  if (!search) return searchPage();
  const changing = state().draft?.changes;
  const minutes = Number(from.slice(0, 2)) * 60 + Number(from.slice(2));
  const all = connections(search.from, search.to, search.date).filter((t) => t.changes <= Number(search.max) && upcoming(t));
  const found = all.findIndex((t) => t.departure >= minutes);
  const start = found < 0 ? Math.max(all.length - SHOWN, 0) : found;
  const at = (i) => `#/results/${clock(all[i].departure).replace(':', '')}`;
  const fare = changing ? state().journeys.find((j) => j.reference === changing) : null;
  return [
    h('h1', null, `${search.from} → ${search.to}`),
    h('p', null, `${longDay(search.date)} · ${search.travellers} × ${CLASSES[search.travel]}`),
    fare && h('p', { class: 'deal' }, `You are changing journey ${fare.reference}. Choose the new connection.`),
    !all.length && h('p', null, 'No connections left on this day.'),
    start > 0 && h('p', null, h('a', { class: 'button', href: at(Math.max(start - SHOWN, 0)) }, 'Earlier')),
    h('ul', { class: 'lines' }, all.slice(start, start + SHOWN).map((trip) => h('li', null,
      h('p', { class: 'times' }, `${clock(trip.departure)} – ${clock(trip.arrival)}`),
      h('p', { class: 'small' }, `${duration(trip)} · ${changesText(trip.changes)}${trip.bikes ? ' · takes bicycles' : ''}`),
      trip.soldOut === search.travel
        ? h('p', { class: 'warn' }, `${CLASSES[search.travel]} is sold out`)
        : h('p', { class: 'row' }, h('strong', null, `from ${euro(price(trip, search.travel, 'saver', store.today()))}`),
          h('a', { class: 'button', href: `#/connection/${trip.id}`, 'aria-label': `Choose the ${clock(trip.departure)} train` }, 'Choose'))))),
    start + SHOWN < all.length && h('p', null, h('a', { class: 'button', href: at(start + SHOWN) }, 'Later')),
  ];
}

function connectionPage([id]) {
  const trip = connectionById(id);
  const search = state().search;
  if (!search) return searchPage();
  const changing = state().draft?.changes;
  if (changing) return confirmChange(trip, state().journeys.find((j) => j.reference === changing));
  const choose = (fare) => {
    change((data, log) => {
      data.draft = { trip, travel: search.travel, fare, travellers: Array(Number(search.travellers)).fill(''), seats: [], carriage: null, bags: 0, bikes: 0 };
      log(`Chosen: ${trip.from} to ${trip.to}, ${trip.date} ${clock(trip.departure)}, ${FARES[fare].name}`, { trip: trip.id, fare });
    });
    go('#/travellers');
  };
  return [
    h('h1', null, 'Your connection'), summary(trip), route(trip),
    h('h2', null, 'Ticket'),
    h('ul', { class: 'lines' }, Object.entries(FARES).map(([key, fare]) => h('li', null,
      h('h3', null, `${fare.name}: ${euro(price(trip, search.travel, key, store.today()))} each`),
      h('p', { class: 'small' }, fare.text),
      h('button', { type: 'button', onclick: () => choose(key) }, `Take ${fare.name}`)))),
  ];
}

const STEPS = [['travellers', 'Travellers'], ['seats', 'Seats'], ['baggage', 'Baggage'], ['pay', 'Pay']];
const stepList = (now) => h('ol', { class: 'steps' }, STEPS.map(([key, name]) => h('li', { 'aria-current': key === now ? 'step' : null }, name)));

const needDraft = (make) => () => (state().draft?.trip ? make(state().draft) : searchPage());

const travellersPage = needDraft((draft) => {
  const inputs = draft.travellers.map((name, i) => h('input', { id: `t${i}`, autocomplete: 'name', value: name || (i === 0 ? 'Robin Sample' : '') }));
  const found = h('div');
  const submit = (event) => {
    event.preventDefault();
    const names = inputs.map((input) => input.value.trim());
    const problems = names.map((name, i) => name.split(/\s+/).length < 2 && `Traveller ${i + 1}: first and last name.`).filter(Boolean);
    found.replaceChildren(...[errors(problems)].filter(Boolean));
    if (problems.length) return;
    change((data, log) => { data.draft.travellers = names; log('Travellers named', { travellers: names }); });
    go('#/seats');
  };
  return [h('h1', null, 'Who is travelling?'), stepList('travellers'),
    h('form', { onsubmit: submit, novalidate: true }, found, inputs.map((input, i) => field(`Name of traveller ${i + 1}`, input)),
      h('button', { type: 'submit', class: 'primary' }, 'Continue to seats'))];
});

const seatsPage = needDraft((draft) => {
  const carriages = CARRIAGES[draft.travel];
  const carriage = draft.carriage ?? carriages[0];
  const setCarriage = (value) => { change((data) => { data.draft.carriage = Number(value); data.draft.seats = []; }); redraw(); };
  const toggle = (number) => {
    change((data) => {
      const chosen = data.draft.seats;
      data.draft.carriage = carriage;
      data.draft.seats = chosen.includes(number) ? chosen.filter((n) => n !== number) : [...chosen, number].slice(-data.draft.travellers.length);
    });
    redraw();
  };
  const all = seats(draft.trip, carriage);
  return [
    h('h1', null, 'Seats'), stepList('seats'),
    h('p', null, draft.travel === 'first' ? 'Seat reservation is included.' : `A reservation costs ${euro(SEAT_PRICE)} for each seat. It is not needed.`),
    field('Carriage', select({ id: 'carriage', onchange: (e) => setCarriage(e.target.value) },
      carriages.map((c) => [c, `Carriage ${c}${c === QUIET ? ', quiet' : ''}`]), carriage)),
    h('p', { class: 'small' }, 'Rows 1 to 6 face forward, 7 to 12 backward. Rows 6 and 7 share a table. A and D are at the window.'),
    h('div', { class: 'carriage' }, all.map((seat, i) => [
      h('button', {
        type: 'button', class: 'seat', disabled: seat.taken, 'aria-pressed': String(draft.seats.includes(seat.number)),
        'aria-label': `Seat ${seat.number}, ${seat.where}, facing ${seat.facing}${seat.table ? ', at a table' : ''}${seat.taken ? ', taken' : ''}`,
        onclick: () => toggle(seat.number),
      }, seat.number),
      i % 4 === 1 && h('span', { 'aria-hidden': 'true' })])),
    h('p', { role: 'status' }, draft.seats.length ? `Chosen: ${draft.seats.join(', ')} in carriage ${carriage}` : 'No seat chosen.'),
    h('button', {
      type: 'button', class: 'primary',
      onclick: () => {
        change((data, log) => log(`Seats: ${data.draft.seats.join(', ') || 'none'}`, { carriage: data.draft.carriage, seats: data.draft.seats }));
        go('#/baggage');
      },
    }, 'Continue to baggage'),
  ];
});

const baggagePage = needDraft((draft) => {
  const count = (id, chosen) => select({ id }, [0, 1, 2, 3, 4].map((n) => [n, n]), chosen);
  const bags = count('bags', draft.bags);
  const bikes = count('bikes', draft.bikes);
  return [
    h('h1', null, 'Baggage'), stepList('baggage'),
    h('p', null, 'One suitcase and one small bag each are included.'),
    field(`Extra suitcases, ${euro(BAG_PRICE)} each`, bags),
    draft.trip.bikes ? field(`Bicycles, ${euro(BIKE_PRICE)} each`, bikes) : h('p', { class: 'warn' }, 'This connection does not take bicycles.'),
    h('button', {
      type: 'button', class: 'primary',
      onclick: () => {
        change((data, log) => {
          data.draft.bags = Number(bags.value);
          data.draft.bikes = data.draft.trip.bikes ? Number(bikes.value) : 0;
          log('Baggage chosen', { bags: data.draft.bags, bikes: data.draft.bikes });
        });
        go('#/pay');
      },
    }, 'Continue to payment'),
  ];
});

const costOf = (draft) => total({ ...draft, travellers: draft.travellers.length, seats: draft.seats.length }, store.today());

function buy() {
  const reference = change((data, log) => {
    const draft = data.draft;
    const code = hashOf(`${draft.trip.id} ${data.journeys.length}`).toString(36).toUpperCase().padStart(5, '0').slice(-5);
    const journey = { reference: `NL-${code}`, ...draft, paid: costOf(draft).total, cancelled: false };
    data.journeys.push(journey);
    data.draft = null;
    log(`Booked and paid: ${journey.reference}, ${euro(journey.paid)}`, journey);
    return journey.reference;
  });
  go(`#/journey/${reference}`);
}

const payPage = needDraft((draft) => {
  if (draft.travellers.some((name) => !name)) return travellersPage();
  const sum = costOf(draft);
  const paid = h('input', { type: 'checkbox', id: 'card' });
  const button = h('button', { type: 'button', class: 'primary', disabled: true, onclick: buy }, `Pay ${euro(sum.total)}`);
  paid.addEventListener('change', () => { button.disabled = !paid.checked; });
  return [
    h('h1', null, 'Check and pay'), stepList('pay'), summary(draft.trip),
    h('p', null, `${FARES[draft.fare].name}, ${CLASSES[draft.travel]}. ${draft.travellers.join(', ')}.`),
    h('p', null, draft.seats.length ? `Carriage ${draft.carriage}, seats ${draft.seats.join(', ')}.` : 'No reserved seats.'),
    h('dl', { class: 'sums' },
      h('dt', null, 'Tickets'), h('dd', null, euro(sum.tickets)),
      h('dt', null, 'Reservation'), h('dd', null, euro(sum.seating)),
      h('dt', null, 'Baggage'), h('dd', null, euro(sum.luggage)),
      h('dt', { class: 'total' }, 'Total'), h('dd', { class: 'total' }, euro(sum.total))),
    h('label', { class: 'choice' }, paid, h('span', null, `Pay with the ${CARD}`)),
    button,
  ];
});

const journeys = () => [
  h('h1', null, 'My journeys'),
  h('ul', { class: 'lines' }, state().journeys.toSorted((a, b) => a.trip.date.localeCompare(b.trip.date)).map((j) => h('li', null,
    h('a', { href: `#/journey/${j.reference}` }, `${j.trip.from} → ${j.trip.to}`),
    h('p', { class: 'small' }, `${longDay(j.trip.date)}, ${clock(j.trip.departure)} · ${j.reference}${j.cancelled ? ' · cancelled' : upcoming(j.trip) ? '' : ' · travelled'}`)))),
];

function cancel(reference) {
  change((data, log) => {
    const journey = data.journeys.find((j) => j.reference === reference);
    const rule = cancelRule(journey, store.today(), store.nowMinutes());
    journey.cancelled = true;
    log(`Cancelled ${reference}, ${euro(rule.refund)} back`, { reference, refund: rule.refund, fee: rule.fee });
  });
  redraw();
}

function startChange(journey) {
  change((data) => {
    data.draft = { changes: journey.reference };
    data.search = {
      from: journey.trip.from, to: journey.trip.to, date: journey.trip.date, time: clock(journey.trip.departure),
      travellers: String(journey.travellers.length), travel: journey.travel, max: '2',
    };
  });
  go('#/change');
}

function changePage() {
  const { draft, search } = state();
  if (!draft?.changes) return journeys();
  const date = h('input', { id: 'date', type: 'date', min: store.today(), value: search.date });
  const time = h('input', { id: 'time', type: 'time', value: search.time });
  const submit = (event) => {
    event.preventDefault();
    if (!isDay(date.value) || date.value < store.today() || !time.value) return;
    change((data) => { Object.assign(data.search, { date: date.value, time: time.value }); });
    go(`#/results/${time.value.replace(':', '')}`);
  };
  return [h('h1', null, `Change journey ${draft.changes}`), h('p', null, `${search.from} → ${search.to}. The stations stay the same.`),
    h('form', { onsubmit: submit }, field('New day', date), field('Leaving from', time), h('button', { type: 'submit', class: 'primary' }, 'Show connections'))];
}

function confirmChange(trip, journey) {
  const rule = changeRule(journey, store.today(), store.nowMinutes());
  if (!rule.allowed) return journeyPage([journey.reference]);
  const cost = changeCost(journey, trip, store.today());
  const confirm = () => {
    change((data, log) => {
      const kept = data.journeys.find((j) => j.reference === journey.reference);
      const before = { trip: kept.trip.id, seats: kept.seats };
      Object.assign(kept, { trip, seats: [], carriage: null, bikes: trip.bikes ? kept.bikes : 0, paid: cost.paidAfter });
      data.draft = null;
      log(`Changed ${kept.reference} to ${trip.date} ${clock(trip.departure)}: ${euro(cost.pay)}`,
        { reference: kept.reference, before, after: trip.id, fee: rule.fee, paid: cost.pay });
    });
    go(`#/journey/${journey.reference}`);
  };
  return [
    h('h1', null, 'Confirm the change'), summary(trip), route(trip),
    h('p', null, `Fee ${euro(rule.fee)}. New price ${euro(cost.newPrice)}, paid before ${euro(journey.paid)}.`),
    journey.seats.length > 0 && h('p', { class: 'warn' }, 'Reserved seats are not carried over.'),
    h('p', null, h('strong', null, cost.pay >= 0 ? `To pay now: ${euro(cost.pay)}` : `You get back: ${euro(-cost.pay)}`)),
    h('button', { type: 'button', class: 'primary', onclick: confirm }, 'Change the journey'),
  ];
}

function journeyPage([reference]) {
  const journey = state().journeys.find((j) => j.reference === reference);
  if (!journey) return journeys();
  const now = [store.today(), store.nowMinutes()];
  const changing = changeRule(journey, ...now);
  const cancelling = cancelRule(journey, ...now);
  const sure = h('div');
  const ask = () => sure.replaceChildren(h('div', { class: 'box' },
    h('p', null, `Cancel this journey? You get back ${euro(cancelling.refund)}; the fee is ${euro(cancelling.fee)}.`),
    h('button', { type: 'button', class: 'danger', onclick: () => cancel(reference) }, 'Yes, cancel it'), ' ',
    h('button', { type: 'button', onclick: () => sure.replaceChildren() }, 'Keep it')));
  return [
    h('h1', null, `Journey ${journey.reference}`),
    journey.cancelled && h('p', { class: 'warn', role: 'status' }, 'Cancelled'),
    summary(journey.trip), route(journey.trip),
    h('p', null, `${FARES[journey.fare].name}, ${CLASSES[journey.travel]}. ${journey.travellers.join(', ')}.`),
    h('p', null, journey.seats.length ? `Carriage ${journey.carriage}, seats ${journey.seats.join(', ')}.` : 'No reserved seats.'),
    h('p', null, `Extra suitcases: ${journey.bags}. Bicycles: ${journey.bikes}. Paid: ${euro(journey.paid)}.`),
    !journey.cancelled && upcoming(journey.trip) && [
      h('p', { class: 'small' }, FARES[journey.fare].text),
      changing.allowed ? h('button', { type: 'button', onclick: () => startChange(journey) }, 'Change the journey') : h('p', { class: 'small' }, changing.why),
      ' ',
      cancelling.allowed ? h('button', { type: 'button', class: 'danger', onclick: ask }, 'Cancel the journey') : h('p', { class: 'small' }, cancelling.why),
      sure,
    ],
  ];
}

// A new search ends a change that was begun.
const home = () => {
  if (state().draft?.changes) change((data) => { data.draft = null; });
  return searchPage();
};

redraw = router(main, {
  '': home, results, connection: connectionPage, travellers: travellersPage, seats: seatsPage, baggage: baggagePage, pay: payPage,
  journeys, journey: journeyPage, change: changePage,
});
