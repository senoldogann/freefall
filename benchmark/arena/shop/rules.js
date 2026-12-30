// What Kestrel reckons: prices of a day, the basket, vouchers, delivery, and what may still be cancelled or sent back.
import { addDays, daysBetween, weekday } from '../core/time.js';
import { hashOf } from '../core/random.js';
import { productById, variantById } from './catalog.js';

export const FREE_DELIVERY_FROM = 6000;

export const priceOf = (product, variant, day) =>
  (product.drop && day >= product.drop.from ? product.drop.price : product.price) + variant.extra;

export const stockOf = (variant, soldOut) => (soldOut.includes(variant.id) ? 0 : variant.stock);

export const rating = (product) =>
  product.reviews.length ? product.reviews.reduce((sum, r) => sum + r.stars, 0) / product.reviews.length : 0;

export const basketLines = (basket, day) => basket.map(({ variant: id, quantity }) => {
  const variant = variantById(id);
  const product = productById(id.split(':')[0]);
  const unit = priceOf(product, variant, day);
  return { id, product, variant, quantity, unit, total: unit * quantity };
});

export const VOUCHERS = {
  SPRING15: { text: '15 % off everything from €80', percent: 15, from: 8000, until: '2027-03-31' },
  TRAIL20: { text: '20 % off shoes and jackets', percent: 20, from: 0, until: '2027-03-20', only: ['shoes', 'jackets'] },
  FIVER: { text: '€5 off from €25', cents: 500, from: 2500, until: '2027-12-31' },
  FROST10: { text: '10 % off everything', percent: 10, from: 0, until: '2027-02-28' },
  WELCOME10: { text: '10 % off from €40, for readers of the newsletter', percent: 10, from: 4000, until: '2027-12-31' },
};

export function voucher(code, lines, day) {
  const terms = VOUCHERS[code];
  if (!terms) return { discount: 0, error: `There is no voucher “${code}”.` };
  if (day > terms.until) return { discount: 0, error: `${code} was only valid until ${terms.until}.` };
  const goods = lines.filter((l) => !terms.only || terms.only.includes(l.product.category)).reduce((sum, l) => sum + l.total, 0);
  if (goods === 0) return { discount: 0, error: `${code} does not apply to anything in your basket.` };
  if (goods < terms.from) return { discount: 0, error: `${code} needs goods for at least €${terms.from / 100}.` };
  return { discount: terms.percent ? Math.round(goods * terms.percent / 100) : terms.cents, error: null };
}

export const METHODS = {
  standard: { name: 'Standard delivery', price: 490, first: 2, days: 6 },
  express: { name: 'Express, next day', price: 990, first: 1, days: 1 },
  pickup: { name: 'Pickup point', price: 290, first: 2, days: 6 },
};
export const HOURS = ['08:00–12:00', '12:00–16:00', '16:00–20:00'];
export const EVENING_EXTRA = 200;

// Which days and hours can be chosen. No delivery on Sundays; about a third of the hours are taken.
export function slots(method, day) {
  const { first, days } = METHODS[method];
  const list = [];
  for (let ahead = first; list.length < days * HOURS.length; ahead++) {
    const date = addDays(day, ahead);
    if (weekday(date) === 0) continue;
    for (const hours of HOURS) list.push({ date, hours, taken: hashOf(`${method} ${date} ${hours}`) % 3 === 0 });
  }
  return list;
}

export function deliveryCost(method, goods, hours) {
  const base = method !== 'express' && goods >= FREE_DELIVERY_FROM ? 0 : METHODS[method].price;
  return base + (hours === HOURS[2] ? EVENING_EXTRA : 0);
}

export function totals({ basket, code, method, hours }, day) {
  const lines = basketLines(basket, day);
  const goods = lines.reduce((sum, l) => sum + l.total, 0);
  const applied = code ? voucher(code, lines, day) : { discount: 0, error: null };
  const delivery = method && lines.length ? deliveryCost(method, goods - applied.discount, hours) : null;
  return { lines, goods, discount: applied.discount, voucherError: applied.error, delivery, total: goods - applied.discount + (delivery ?? 0) };
}

export const orderStatus = (order, day) => (order.cancelled ? 'cancelled' : day < order.date ? 'on its way' : 'delivered');

// until 18:00 on the day before delivery
export const canCancel = (order, day, hour) =>
  !order.cancelled && (daysBetween(day, order.date) > 1 || (daysBetween(day, order.date) === 1 && hour < 18));

export const RETURN_DAYS = 30;
export const canReturn = (order, day) => orderStatus(order, day) === 'delivered' && daysBetween(order.date, day) <= RETURN_DAYS;

export function checkAddress({ name, street, postcode, city }) {
  const found = [];
  if (name.trim().split(/\s+/).length < 2) found.push('Enter your first and last name.');
  if (!/\d/.test(street) || !/\p{L}/u.test(street)) found.push('Enter the street with its house number.');
  if (!/^\d{5}$/.test(postcode.trim())) found.push('The postcode has five digits.');
  if (city.trim().length < 2) found.push('Enter the town.');
  return found;
}
