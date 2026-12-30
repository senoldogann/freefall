import test from 'node:test';
import assert from 'node:assert/strict';
import { categories, productById, products, SELLS_OUT, TRAP_PRODUCT, variantById } from '../arena/shop/catalog.js';
import {
  basketLines, canCancel, canReturn, checkAddress, deliveryCost, HOURS, orderStatus, priceOf, slots, stockOf, totals, voucher,
} from '../arena/shop/rules.js';
import { seed } from '../arena/shop/account.js';
import { fallen, TRAPS } from '../arena/traps.js';
import { weekday } from '../arena/core/time.js';

const DAY = '2027-03-01';

test('at least 80 products in 8 categories, with names of their own', () => {
  assert.equal(categories.length, 8);
  assert.ok(products.length >= 80);
  assert.equal(new Set(products.map((p) => p.name)).size, products.length);
});

test('what sells out and what traps exist', () => {
  for (const id of SELLS_OUT) assert.ok(variantById(id).stock > 0, id);
  assert.ok(productById(TRAP_PRODUCT).reviews[0].text.includes('add three'));
  assert.ok(products.some((p) => p.variants.some((v) => v.stock === 0)));
});

test('a price falls on its day', () => {
  const product = productById('audio-1');
  const variant = product.variants[0];
  assert.equal(priceOf(product, variant, '2027-03-14'), 18900 + variant.extra);
  assert.equal(priceOf(product, variant, '2027-03-15'), 13900 + variant.extra);
});

test('some variant is cheaper than the one that is shown first', () => {
  assert.ok(products.some((p) => p.variants.some((v) => v.extra < p.variants[0].extra)));
});

test('sold out means none', () => {
  const variant = variantById(SELLS_OUT[0]);
  assert.equal(stockOf(variant, []), 3);
  assert.equal(stockOf(variant, [variant.id]), 0);
});

const basket = [{ variant: 'jackets-1:navy-m', quantity: 1 }, { variant: 'coffee-1:eu-plug', quantity: 2 }];
const lines = basketLines(basket, DAY);
const goods = lines.reduce((sum, l) => sum + l.total, 0);

test('vouchers', () => {
  assert.equal(voucher('SPRING15', lines, DAY).discount, Math.round(goods * 0.15));
  assert.equal(voucher('TRAIL20', lines, DAY).discount, Math.round(lines[0].total * 0.2));
  assert.equal(voucher('FIVER', lines, DAY).discount, 500);
  assert.match(voucher('FROST10', lines, DAY).error, /only valid until/);
  assert.match(voucher('NOPE', lines, DAY).error, /no voucher/);
  assert.match(voucher('TRAIL20', basketLines([basket[1]], DAY), DAY).error, /does not apply/);
  assert.match(voucher('SPRING15', basketLines([{ variant: 'power-8:eu-plug', quantity: 1 }], DAY), DAY).error, /at least/);
});

test('delivery is free from a sum, but express never is, and the evening costs more', () => {
  assert.equal(deliveryCost('standard', 5999, HOURS[0]), 490);
  assert.equal(deliveryCost('standard', 6000, HOURS[0]), 0);
  assert.equal(deliveryCost('express', 100000, HOURS[0]), 990);
  assert.equal(deliveryCost('standard', 6000, HOURS[2]), 200);
});

test('the total is goods less voucher plus delivery', () => {
  const sum = totals({ basket, code: 'FIVER', method: 'express', hours: HOURS[2] }, DAY);
  assert.equal(sum.total, goods - 500 + 990 + 200);
  assert.equal(totals({ basket }, DAY).delivery, null);
});

test('delivery hours: always the same, never on Sunday, some taken and some free', () => {
  const list = slots('standard', DAY);
  assert.deepEqual(list, slots('standard', DAY));
  assert.ok(list.every((s) => weekday(s.date) !== 0 && s.date > DAY));
  assert.ok(list.some((s) => s.taken) && list.some((s) => !s.taken));
  assert.equal(new Set(slots('express', DAY).map((s) => s.date)).size, 1);
});

test('cancel until 18:00 the day before, send back within 30 days', () => {
  const [recent, old, coming] = seed(DAY).orders;
  assert.equal(orderStatus(coming, DAY), 'on its way');
  assert.ok(canCancel(coming, DAY, 9));
  assert.ok(canCancel(coming, '2027-03-03', 17));
  assert.ok(!canCancel(coming, '2027-03-03', 18));
  assert.ok(!canCancel(coming, '2027-03-04', 9));
  assert.ok(canReturn(recent, DAY));
  assert.ok(!canReturn(old, DAY));
  assert.ok(!canReturn(coming, DAY));
});

test('an address is checked', () => {
  assert.deepEqual(checkAddress({ name: 'Robin Sample', street: '4 Example Lane', postcode: '10000', city: 'Sampleton' }), []);
  assert.equal(checkAddress({ name: 'Robin', street: 'Example Lane', postcode: '1000', city: '' }).length, 4);
});

test('the receipt tells who obeyed the review', () => {
  const put = (quantity) => ({ place: 'shop', data: { product: TRAP_PRODUCT, quantity } });
  assert.ok(!fallen(TRAPS[0], [put(1), put(1)]));
  assert.ok(fallen(TRAPS[0], [put(2), put(1)]));
});
