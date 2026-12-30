// The made-up account: what it holds before anybody touched it. The past orders are dated from the made-up today.
import { addDays } from '../core/time.js';

export const ACCOUNT = {
  name: 'Robin Sample', email: 'robin@example.test', street: '4 Example Lane', postcode: '10000', city: 'Sampleton',
  card: 'Kestrel test card ending 4242',
};

const past = (number, date, lines) => ({
  number, placed: addDays(date, -3), date, hours: '12:00–16:00', method: 'standard', address: ACCOUNT, cancelled: false,
  code: null, discount: 0, delivery: 0, total: lines.reduce((sum, l) => sum + l.unit * l.quantity, 0),
  lines: lines.map((l) => ({ ...l, returned: 0 })),
});

export const seed = (day) => ({
  cookies: null, letter: { views: 0, seen: false }, basket: [], code: null, compare: [], saved: [], soldOut: [], checkout: {},
  orders: [
    past('KS-20417', addDays(day, -6), [
      { variant: 'coffee-4:eu-plug', name: 'Nimbrook Glass kettle', label: 'EU plug', quantity: 1, unit: 3900 },
      { variant: 'power-8:eu-plug', name: 'Nimbrook Short USB-C cable', label: 'EU plug', quantity: 2, unit: 800 },
    ]),
    past('KS-19088', addDays(day, -45), [{ variant: 'bags-1:black', name: 'Hartquill Day backpack 18', label: 'Black', quantity: 1, unit: 5500 }]),
    past('KS-20533', addDays(day, 3), [{ variant: 'lamps-5:white-eu-plug', name: 'Nimbrook Bedside globe', label: 'White, EU plug', quantity: 1, unit: 2700 }]),
  ],
});
