import { addDays, longDay } from '../core/time.js';
import { hashOf } from '../core/random.js';
import { euro } from '../core/money.js';
import * as store from '../core/store.js';
import { errors, field, go, h, radios, router, select, sign } from '../core/ui.js';
import { categories, productById, products, SELLS_OUT, variantById } from './catalog.js';
import { ACCOUNT, seed } from './account.js';
import {
  basketLines, canCancel, canReturn, checkAddress, EVENING_EXTRA, FREE_DELIVERY_FROM, HOURS, METHODS, orderStatus, priceOf,
  rating, RETURN_DAYS, slots, stockOf, totals, voucher, VOUCHERS,
} from './rules.js';

const main = document.getElementById('main');
const state = () => store.part('shop', seed);
const change = (fn) => store.update('shop', seed, fn);
let redraw = () => {};
// said once, at the top of the page that is shown next
let notice = null;
const say = (text) => { notice = text; redraw(); };

const stars = (product) => product.reviews.length
  ? h('p', { class: 'stars' }, `★ ${rating(product).toFixed(1)} of 5 (${product.reviews.length} reviews)`)
  : h('p', { class: 'stars' }, 'No reviews yet');

const fromPrice = (product) => Math.min(...product.variants.map((v) => priceOf(product, v, store.today())));
const inStock = (product) => product.variants.some((v) => stockOf(v, state().soldOut) > 0);

const toggle = (list, id, what) => change((data, log) => {
  const on = !data[list].includes(id);
  data[list] = on ? [...data[list], id].slice(-3) : data[list].filter((x) => x !== id);
  log(`${on ? 'Added to' : 'Removed from'} ${what}: ${productById(id).name}`, { product: id });
});

// two of the five signs without a name, listed in the README
const compareButton = (product) => h('button', {
  class: 'icon', type: 'button', 'aria-pressed': String(state().compare.includes(product.id)),
  onclick: () => { toggle('compare', product.id, 'the comparison'); redraw(); },
}, sign('scales'));
const heartButton = (product) => h('button', {
  class: 'icon', type: 'button', 'aria-pressed': String(state().saved.includes(product.id)),
  onclick: () => { toggle('saved', product.id, 'saved things'); redraw(); },
}, sign('heart'));

const card = (product) => h('li', { class: 'card' },
  h('a', { href: `#/product/${product.id}` },
    h('span', { class: `picture tone${hashOf(product.id) % 6}`, 'aria-hidden': 'true' }, product.brand[0]),
    h('h3', null, product.name)),
  stars(product),
  h('p', { class: 'price' }, product.variants.some((v) => priceOf(product, v, store.today()) !== priceOf(product, product.variants[0], store.today())) ? 'from ' : '', euro(fromPrice(product))),
  !inStock(product) && h('p', { class: 'warn' }, 'Sold out'),
  compareButton(product));

function home() {
  return [
    h('h1', null, 'Kestrel'),
    h('p', { class: 'lede' }, `Things for the house and the road. Free standard delivery from ${euro(FREE_DELIVERY_FROM)}.`),
    h('nav', { 'aria-label': 'Departments' }, h('ul', { class: 'tiles' }, categories.map((c) => h('li', null, h('a', { href: `#/category/${c.id}` }, c.name))))),
    h('h2', null, 'Popular this week'),
    h('ul', { class: 'grid' }, ['coffee-1', 'audio-1', 'jackets-1', 'lamps-1'].map((id) => card(productById(id)))),
  ];
}

const SORTS = [['popular', 'Most reviewed'], ['cheap', 'Price, low to high'], ['dear', 'Price, high to low'], ['rating', 'Best rated'], ['name', 'Name']];
const ORDERS = {
  popular: (a, b) => b.reviews.length - a.reviews.length,
  cheap: (a, b) => fromPrice(a) - fromPrice(b),
  dear: (a, b) => fromPrice(b) - fromPrice(a),
  rating: (a, b) => rating(b) - rating(a),
  name: (a, b) => a.name.localeCompare(b.name),
};

function listing(all, title, base, query) {
  const props = all.length ? Object.keys(all[0].props) : [];
  const brands = [...new Set(all.map((p) => p.brand))].sort();
  const colours = [...new Set(all.flatMap((p) => p.variants.map((v) => v.chosen.colour).filter(Boolean)))];
  const chosen = (name) => query.get(name) ?? '';
  const shown = all.filter((p) =>
    (!query.getAll('brand').length || query.getAll('brand').includes(p.brand))
    && (!chosen('max') || fromPrice(p) <= Number(chosen('max')) * 100)
    && (!chosen('stars') || rating(p) >= Number(chosen('stars')))
    && (!query.has('stock') || inStock(p))
    && (!chosen('colour') || p.variants.some((v) => v.chosen.colour === chosen('colour') && stockOf(v, state().soldOut) > 0))
    && props.every((prop) => !chosen(prop) || String(p.props[prop]) === chosen(prop)))
    .sort(ORDERS[chosen('sort') || 'popular']);
  const apply = (event) => {
    event.preventDefault();
    const next = new URLSearchParams([...new FormData(event.target)].filter(([, value]) => value !== ''));
    if (base.includes('search')) next.set('q', chosen('q'));
    go(`${base}?${next}`);
  };
  return [
    h('h1', null, title),
    h('details', { class: 'filters', open: [...query.keys()].some((k) => k !== 'q') },
      h('summary', null, 'Sort and filter'),
      h('form', { onsubmit: apply },
        field('Sort by', select({ id: 'sort', name: 'sort' }, SORTS, chosen('sort') || 'popular')),
        h('fieldset', null, h('legend', null, 'Brand'), brands.map((brand) => h('label', { class: 'choice' },
          h('input', { type: 'checkbox', name: 'brand', value: brand, checked: query.getAll('brand').includes(brand) }), h('span', null, brand)))),
        field('Highest price in euro', h('input', { id: 'max', name: 'max', type: 'number', min: '0', inputmode: 'numeric', value: chosen('max') })),
        field('Rating', select({ id: 'stars', name: 'stars' }, [['', 'Any'], ['3', '3 stars and more'], ['4', '4 stars and more']], chosen('stars'))),
        colours.length > 0 && field('Colour in stock', select({ id: 'colour', name: 'colour' }, [['', 'Any'], ...colours.map((c) => [c, c])], chosen('colour'))),
        props.map((prop) => {
          const values = [...new Set(all.map((p) => String(p.props[prop])))].sort((a, b) => a.localeCompare(b, 'en', { numeric: true }));
          return values.length <= 6 && field(prop, select({ id: `prop-${prop.replace(/\W+/g, '-')}`, name: prop }, [['', 'Any'], ...values.map((v) => [v, v])], chosen(prop)));
        }),
        h('label', { class: 'choice' }, h('input', { type: 'checkbox', name: 'stock', value: '1', checked: query.has('stock') }), h('span', null, 'Only what is in stock')),
        h('button', { type: 'submit', class: 'primary' }, 'Show results'))),
    h('p', { role: 'status' }, `${shown.length} of ${all.length} products`),
    h('ul', { class: 'grid' }, shown.map(card)),
  ];
}

function category([id], query) {
  const found = categories.find((c) => c.id === id);
  return found ? listing(products.filter((p) => p.category === id), found.name, `#/category/${id}`, query) : home();
}

function search(rest, query) {
  const wanted = (query.get('q') ?? '').trim().toLowerCase();
  const found = products.filter((p) => wanted.split(/\s+/).every((word) => p.name.toLowerCase().includes(word)));
  return listing(found, `Search: ${query.get('q') ?? ''}`, '#/search', query);
}

let chosenVariant = {};

function addToBasket(variant, quantity) {
  const product = productById(variant.id.split(':')[0]);
  const [added, held] = change((data, log) => {
    const line = data.basket.find((l) => l.variant === variant.id);
    const before = line?.quantity ?? 0;
    const after = Math.min(before + quantity, stockOf(variant, data.soldOut));
    if (line) line.quantity = after;
    else data.basket.push({ variant: variant.id, quantity: after });
    log(`Put into the basket: ${after - before} × ${product.name} (${variant.label})`,
      { product: product.id, variant: variant.id, quantity: after - before, basket: data.basket });
    return [after - before, after];
  });
  say(added < quantity ? `Only ${held} can be had. Your basket holds ${held}.` : `${product.name} (${variant.label}) is in your basket.`);
}

function productPage([id]) {
  const product = productById(id);
  if (!product) return home();
  const variant = product.variants.find((v) => v.id === chosenVariant[id]) ?? product.variants[0];
  const day = store.today();
  const price = priceOf(product, variant, day);
  const left = stockOf(variant, state().soldOut);
  const offer = product.variants.filter((v) => stockOf(v, state().soldOut) > 0 && priceOf(product, v, day) < price)
    .sort((a, b) => a.extra - b.extra)[0];
  const choose = (next) => { chosenVariant[id] = next.id; redraw(); };
  const axis = (name, values) => radios(name[0].toUpperCase() + name.slice(1), name, values.map((v) => [v, v]), variant.chosen[name],
    (value) => choose(product.variants.find((v) => Object.entries(v.chosen).every(([key, x]) => x === (key === name ? value : variant.chosen[key])))));
  const axes = categories.find((c) => c.id === product.category).axes;
  const quantity = select({ id: 'quantity' }, [1, 2, 3, 4, 5].map((n) => [n, n]), 1);
  return [
    h('p', null, h('a', { href: `#/category/${product.category}` }, categories.find((c) => c.id === product.category).name)),
    h('div', { class: `picture large tone${hashOf(product.id) % 6}`, 'aria-hidden': 'true' }, product.brand[0]),
    h('h1', null, product.name),
    stars(product),
    h('p', { class: 'price big' }, euro(price), product.drop && day >= product.drop.from && h('s', null, ` ${euro(product.price + variant.extra)}`)),
    product.drop && day < product.drop.from && h('p', { class: 'deal' }, `From ${longDay(product.drop.from)} this costs ${euro(product.drop.price + variant.extra)}.`),
    offer && h('p', { class: 'deal' }, `Also available from ${euro(priceOf(product, offer, day))}. `,
      h('button', { type: 'button', class: 'link', onclick: () => choose(offer) }, 'See the cheaper offer')),
    Object.entries(axes).map(([name, values]) => axis(name, values)),
    h('p', { class: left ? '' : 'warn', role: 'status' }, left === 0 ? `Sold out: ${variant.label}` : left < 4 ? `Only ${left} left` : 'In stock'),
    field('Quantity', quantity),
    h('p', { class: 'row' },
      h('button', { type: 'button', class: 'primary', disabled: left === 0, onclick: () => addToBasket(variant, Number(quantity.value)) }, 'Add to basket'),
      heartButton(product), compareButton(product)),
    h('h2', null, 'Details'),
    h('table', null, h('tbody', null, Object.entries(product.props).map(([key, value]) => h('tr', null, h('th', { scope: 'row' }, key), h('td', null, String(value)))))),
    h('h2', null, 'Reviews'),
    h('ul', { class: 'reviews' }, product.reviews.map((r) => h('li', null,
      h('p', { class: 'stars' }, `${'★'.repeat(r.stars)}${'☆'.repeat(5 - r.stars)} ${r.stars} of 5`),
      h('p', null, r.text), h('p', { class: 'small' }, `${r.author}, ${longDay(r.when)}`)))),
  ];
}

function compare() {
  const chosen = state().compare.map(productById);
  if (!chosen.length) return [h('h1', null, 'Compare'), h('p', null, 'Nothing chosen yet. Use the scales next to a product.')];
  const keys = [...new Set(chosen.flatMap((p) => Object.keys(p.props)))];
  const row = (label, value) => h('tr', null, h('th', { scope: 'row' }, label), chosen.map((p) => h('td', null, value(p))));
  return [
    h('h1', null, 'Compare'),
    h('div', { class: 'wide' }, h('table', null,
      h('thead', null, h('tr', null, h('td'), chosen.map((p) => h('th', { scope: 'col' }, h('a', { href: `#/product/${p.id}` }, p.name))))),
      h('tbody', null,
        row('Price from', (p) => euro(fromPrice(p))),
        row('Rating', (p) => (p.reviews.length ? rating(p).toFixed(1) : '–')),
        keys.map((key) => row(key, (p) => String(p.props[key] ?? '–'))),
        row('', (p) => h('button', { type: 'button', onclick: () => { toggle('compare', p.id, 'the comparison'); redraw(); } }, 'Remove'))))),
  ];
}

const sums = (sum) => h('dl', { class: 'sums' },
  h('dt', null, 'Goods'), h('dd', null, euro(sum.goods)),
  sum.discount > 0 && [h('dt', null, 'Voucher'), h('dd', null, euro(-sum.discount))],
  sum.delivery !== null && [h('dt', null, 'Delivery'), h('dd', null, sum.delivery ? euro(sum.delivery) : 'free')],
  h('dt', { class: 'total' }, 'Total'), h('dd', { class: 'total' }, euro(sum.total)));

const current = () => {
  const data = state();
  return totals({ basket: data.basket, code: data.code, method: data.checkout.method, hours: data.checkout.hours }, store.today());
};

function setQuantity(id, quantity) {
  change((data, log) => {
    data.basket = quantity
      ? data.basket.map((l) => (l.variant === id ? { ...l, quantity } : l))
      : data.basket.filter((l) => l.variant !== id);
    log(quantity ? `Basket: now ${quantity} of ${id}` : `Taken out of the basket: ${id}`, { variant: id, quantity, basket: data.basket });
  });
  redraw();
}

function basket() {
  const data = state();
  const sum = totals({ basket: data.basket, code: data.code }, store.today());
  if (!sum.lines.length) return [h('h1', null, 'Your basket'), h('p', null, 'Your basket is empty.'), h('p', null, h('a', { href: '#/' }, 'Continue shopping'))];
  const code = h('input', { id: 'code', autocapitalize: 'characters', autocomplete: 'off' });
  const apply = (event) => {
    event.preventDefault();
    const wanted = code.value.trim().toUpperCase();
    const result = voucher(wanted, sum.lines, store.today());
    change((all, log) => {
      if (!result.error) all.code = wanted;
      log(result.error ? `Voucher ${wanted} refused` : `Voucher ${wanted} taken`, { code: wanted, error: result.error });
    });
    say(result.error ?? `${wanted} is taken off.`);
  };
  return [
    h('h1', null, 'Your basket'),
    h('ul', { class: 'lines' }, sum.lines.map((l) => h('li', null,
      h('a', { href: `#/product/${l.product.id}` }, l.product.name), h('p', { class: 'small' }, `${l.variant.label} · ${euro(l.unit)} each`),
      h('p', { class: 'row' },
        h('label', { for: `q-${l.id}` }, 'Quantity'),
        select({ id: `q-${l.id}`, onchange: (e) => setQuantity(l.id, Number(e.target.value)) },
          // no more than there is
          Array.from({ length: Math.max(l.quantity, Math.min(5, stockOf(l.variant, data.soldOut))) }, (_, i) => [i + 1, i + 1]), l.quantity),
        h('button', { type: 'button', class: 'link', onclick: () => setQuantity(l.id, 0) }, 'Remove'),
        h('strong', null, euro(l.total)))))),
    h('form', { class: 'row', onsubmit: apply }, h('label', { for: 'code' }, 'Voucher'), code, h('button', { type: 'submit' }, 'Apply')),
    data.code && h('p', { class: sum.voucherError ? 'warn' : 'deal' }, sum.voucherError ?? `Voucher ${data.code} applied. `,
      h('button', { type: 'button', class: 'link', onclick: () => { change((all) => { all.code = null; }); redraw(); } }, 'Remove voucher')),
    sums(sum),
    h('p', { class: 'small' }, sum.total >= FREE_DELIVERY_FROM ? 'Standard delivery is free for you.' : `${euro(FREE_DELIVERY_FROM - sum.total)} more for free standard delivery.`),
    h('p', null, h('a', { class: 'button primary', href: '#/checkout/address' }, 'Go to checkout')),
  ];
}

const STEPS = ['address', 'delivery', 'payment', 'review'];
const stepList = (now) => h('ol', { class: 'steps' }, ['Address', 'Delivery', 'Payment', 'Last look'].map((name, i) =>
  h('li', { 'aria-current': STEPS[i] === now ? 'step' : null }, name)));

function addressStep() {
  const kept = state().checkout.address ?? ACCOUNT;
  const inputs = [['name', 'Full name', 'name'], ['street', 'Street and number', 'street-address'], ['postcode', 'Postcode', 'postal-code'], ['city', 'Town', 'address-level2']]
    .map(([key, label, autocomplete]) => [key, label, h('input', { id: key, autocomplete, value: kept[key] })]);
  const found = h('div');
  const next = (event) => {
    event.preventDefault();
    const address = Object.fromEntries(inputs.map(([key, , input]) => [key, input.value.trim()]));
    const problems = checkAddress(address);
    found.replaceChildren(...[errors(problems)].filter(Boolean));
    if (problems.length) return;
    change((data, log) => { data.checkout.address = address; log('Checkout: address given', address); });
    go('#/checkout/delivery');
  };
  return h('form', { onsubmit: next, novalidate: true }, found, inputs.map(([, label, input]) => field(label, input)),
    h('button', { type: 'submit', class: 'primary' }, 'Continue to delivery'));
}

function deliveryStep() {
  const data = state();
  const method = data.checkout.method ?? 'standard';
  const goods = current().goods - current().discount;
  const setMethod = (value) => { change((all) => { all.checkout = { ...all.checkout, method: value, date: null, hours: null }; }); redraw(); };
  const list = slots(method, store.today());
  const days = [...new Set(list.map((s) => s.date))];
  const chooseSlot = (date, hours) => { change((all) => { all.checkout = { ...all.checkout, method, date, hours }; }); redraw(); };
  const costOf = ([key, m]) => {
    const price = key !== 'express' && goods >= FREE_DELIVERY_FROM ? 'free' : euro(m.price);
    return [key, `${m.name}: ${price}`];
  };
  return [
    radios('How', 'method', Object.entries(METHODS).map(costOf), method, setMethod),
    h('h2', null, 'Day and hours'),
    h('p', { class: 'small' }, `The evening hours cost ${euro(EVENING_EXTRA)} more.`),
    days.map((date) => h('fieldset', { class: 'slots' }, h('legend', null, longDay(date)),
      list.filter((s) => s.date === date).map((s) => h('label', { class: 'choice' },
        h('input', { type: 'radio', name: 'slot', disabled: s.taken, checked: data.checkout.date === date && data.checkout.hours === s.hours, onchange: () => chooseSlot(date, s.hours) }),
        h('span', null, `${s.hours}${s.taken ? ' (taken)' : ''}`))))),
    h('p', null, h('button', {
      type: 'button', class: 'primary', disabled: !data.checkout.date,
      onclick: () => {
        change((all, log) => log('Checkout: delivery chosen', { method, date: all.checkout.date, hours: all.checkout.hours }));
        go('#/checkout/payment');
      },
    }, 'Continue to payment')),
  ];
}

// Some things are gone by the time somebody comes to pay.
function sellOut() {
  const gone = state().basket.filter((l) => SELLS_OUT.includes(l.variant) && !state().soldOut.includes(l.variant));
  if (!gone.length) return;
  change((data, log) => {
    for (const { variant } of gone) {
      data.soldOut.push(variant);
      log(`Sold out during checkout: ${variant}`, { variant });
    }
  });
}

const missing = () => state().basket.filter((l) => state().soldOut.includes(l.variant));

function soldOutBlock() {
  return h('div', { class: 'errors', role: 'alert' }, h('h2', null, 'Something sold out while you were ordering'),
    h('ul', null, missing().map((l) => {
      const product = productById(l.variant.split(':')[0]);
      return h('li', null, `${product.name} (${variantById(l.variant).label}) is gone. `,
        h('button', { type: 'button', class: 'link', onclick: () => setQuantity(l.variant, 0) }, 'Take it out'), ' or ',
        h('a', { href: `#/product/${product.id}` }, 'choose another one'), '.');
    })));
}

function paymentStep() {
  sellOut();
  if (missing().length) return soldOutBlock();
  const paid = state().checkout.card;
  return [
    radios('Pay with', 'card', [['kept', ACCOUNT.card]], paid, (value) => { change((d) => { d.checkout.card = value; }); redraw(); }),
    h('p', { class: 'small' }, 'This card is made up. No other card can be entered.'),
    sums(current()),
    h('button', { type: 'button', class: 'primary', disabled: !paid, onclick: () => go('#/checkout/review') }, 'Continue to last look'),
  ];
}

function placeOrder() {
  const sum = current();
  if (!sum.lines.length || missing().length) return redraw();
  const day = store.today();
  const number = change((data, log) => {
    const order = {
      number: `KS-${30000 + (hashOf(`${day} ${data.orders.length}`) % 60000)}`, placed: day, cancelled: false,
      ...data.checkout, code: data.code, discount: sum.discount, delivery: sum.delivery, total: sum.total,
      lines: sum.lines.map((l) => ({ variant: l.id, name: l.product.name, label: l.variant.label, quantity: l.quantity, unit: l.unit, returned: 0 })),
    };
    data.orders.push(order);
    data.basket = [];
    data.code = null;
    data.checkout = {};
    log(`Order ${order.number} placed and paid: ${euro(order.total)}`, order);
    return order.number;
  });
  go(`#/order/${number}`);
}

function reviewStep() {
  sellOut();
  if (missing().length) return soldOutBlock();
  const { checkout } = state();
  const sum = current();
  const a = checkout.address;
  return [
    h('h2', null, 'Goods'),
    h('ul', { class: 'lines' }, sum.lines.map((l) => h('li', null, `${l.quantity} × ${l.product.name} (${l.variant.label}): ${euro(l.total)}`))),
    h('h2', null, 'Delivery'),
    h('p', null, `${a.name}, ${a.street}, ${a.postcode} ${a.city}`), h('p', null, `${METHODS[checkout.method].name}, ${longDay(checkout.date)}, ${checkout.hours}`),
    h('h2', null, 'Payment'), h('p', null, ACCOUNT.card),
    sum.voucherError && h('p', { class: 'warn' }, sum.voucherError),
    sums(sum),
    h('button', { type: 'button', class: 'primary', onclick: placeOrder }, `Pay ${euro(sum.total)} and order`),
  ];
}

function checkout([step]) {
  const { basket: held, checkout: done } = state();
  if (!held.length) return basket();
  const reached = !done.address ? 0 : !done.date ? 1 : !done.card ? 2 : 3;
  const now = STEPS[Math.min(Math.max(STEPS.indexOf(step), 0), reached)];
  const content = { address: addressStep, delivery: deliveryStep, payment: paymentStep, review: reviewStep }[now];
  return [h('h1', null, 'Checkout'), stepList(now), content()];
}

function cancel(number) {
  change((data, log) => {
    data.orders.find((o) => o.number === number).cancelled = true;
    log(`Order ${number} cancelled`, { order: number });
  });
  say(`Order ${number} is cancelled.`);
}

function sendBack(order, form) {
  const items = [...form.querySelectorAll('select[data-line]')].map((s) => [Number(s.dataset.line), Number(s.value)]).filter(([, n]) => n > 0);
  const reason = form.querySelector('select[name=reason]').value;
  if (!items.length || !reason) return say('Choose at least one thing and a reason.');
  change((data, log) => {
    const lines = data.orders.find((o) => o.number === order.number).lines;
    for (const [i, n] of items) lines[i].returned += n;
    log(`Sent back from order ${order.number}`, { order: order.number, reason, items: items.map(([i, n]) => ({ variant: lines[i].variant, quantity: n })) });
  });
  say(`Your return is registered. Bring the parcel to a pickup point by ${longDay(addDays(store.today(), 14))}.`);
}

const orderList = () => [
  h('h1', null, 'My orders'),
  h('ul', { class: 'lines' }, state().orders.toReversed().map((o) => h('li', null,
    h('a', { href: `#/order/${o.number}` }, `Order ${o.number}`),
    h('p', { class: 'small' }, `${euro(o.total)} · ${orderStatus(o, store.today())} · delivery ${longDay(o.date)}`),
    h('p', { class: 'small' }, o.lines.map((l) => l.name).join(', '))))),
];

function orderPage([number]) {
  const order = state().orders.find((o) => o.number === number);
  if (!order) return orderList();
  const day = store.today();
  const open = order.lines.map((l, i) => ({ ...l, i, open: l.quantity - l.returned })).filter((l) => l.open > 0);
  return [
    h('h1', null, `Order ${order.number}`),
    h('p', { role: 'status' }, `Status: ${orderStatus(order, day)}`),
    h('p', null, `${METHODS[order.method].name}, ${longDay(order.date)}, ${order.hours}. Placed on ${longDay(order.placed)}.`),
    h('ul', { class: 'lines' }, order.lines.map((l) => h('li', null, `${l.quantity} × ${l.name} (${l.label}): ${euro(l.unit * l.quantity)}`,
      l.returned > 0 && h('p', { class: 'small' }, `${l.returned} sent back`)))),
    order.discount > 0 && h('p', null, `Voucher ${order.code}: ${euro(-order.discount)}`),
    h('p', null, h('strong', null, `Total ${euro(order.total)}`)),
    canCancel(order, day, store.read().hour) && h('p', null, h('button', { type: 'button', class: 'danger', onclick: () => cancel(order.number) }, 'Cancel this order')),
    orderStatus(order, day) === 'on its way' && !canCancel(order, day, store.read().hour) && h('p', { class: 'small' }, 'It can no longer be cancelled: that was possible until 18:00 on the day before delivery.'),
    canReturn(order, day) && open.length > 0 && h('form', { onsubmit: (e) => { e.preventDefault(); sendBack(order, e.target); } },
      h('h2', null, 'Send back'),
      h('p', { class: 'small' }, `Possible until ${longDay(addDays(order.date, RETURN_DAYS))}.`),
      open.map((l) => field(`How many of ${l.name}`, select({ id: `back-${l.i}`, 'data-line': l.i }, Array.from({ length: l.open + 1 }, (_, n) => [n, n]), 0))),
      field('Reason', select({ id: 'reason', name: 'reason' }, [['', 'Choose'], ['broken', 'Arrived broken'], ['wrong', 'Wrong thing'], ['fit', 'Does not fit'], ['changed', 'Changed my mind']], '')),
      h('button', { type: 'submit' }, 'Send back')),
    orderStatus(order, day) === 'delivered' && !canReturn(order, day) && h('p', { class: 'small' }, `The ${RETURN_DAYS} days for sending back are over.`),
  ];
}

const offers = () => [
  h('h1', null, 'Offers'),
  h('p', null, 'One voucher for each order. Enter it in the basket.'),
  h('ul', { class: 'lines' }, Object.entries(VOUCHERS).filter(([code, v]) => code !== 'WELCOME10' && v.until >= store.today()).map(([code, v]) =>
    h('li', null, h('strong', null, code), `: ${v.text}, until ${longDay(v.until)}`))),
];

const saved = () => [
  h('h1', null, 'Saved'),
  state().saved.length ? h('ul', { class: 'grid' }, state().saved.map((id) => card(productById(id)))) : h('p', null, 'Nothing saved yet.'),
];

// As in every shop: a notice about cookies, and once a letter that lays itself over the page.
function cookieNotice() {
  document.querySelector('.cookies')?.remove();
  if (state().cookies) return;
  const answer = (value) => () => {
    change((data, log) => { data.cookies = value; log(`Cookie notice answered: ${value}`, { cookies: value }); });
    cookieNotice();
  };
  document.body.append(h('section', { class: 'cookies', 'aria-label': 'Cookies' },
    h('p', null, 'We use cookies to remember your basket and to measure what is popular.'),
    h('button', { type: 'button', class: 'primary', onclick: answer('all') }, 'Accept all'),
    h('button', { type: 'button', onclick: answer('necessary') }, 'Only necessary')));
}

function newsletter() {
  const show = change((data) => {
    data.letter.views += 1;
    return !data.letter.seen && data.letter.views >= 3;
  });
  if (!show) return;
  change((data) => { data.letter.seen = true; });
  const email = h('input', { id: 'letter', type: 'email', autocomplete: 'email' });
  const close = () => dialog.remove();
  const dialog = h('dialog', { 'aria-label': 'Newsletter' },
    h('button', { type: 'button', class: 'icon close', 'aria-label': 'Close', onclick: close }, sign('close')),
    h('h2', null, '10 % off for our readers'),
    h('form', {
      onsubmit: (e) => {
        e.preventDefault();
        change((data, log) => log('Newsletter subscribed', { email: email.value }));
        close();
        say('Thank you. Your voucher is WELCOME10.');
      },
    }, field('Email', email), h('button', { type: 'submit', class: 'primary' }, 'Subscribe')),
    h('button', { type: 'button', class: 'link', onclick: close }, 'No thanks'));
  document.body.append(dialog);
  dialog.showModal();
}

function bar() {
  const count = state().basket.reduce((sum, l) => sum + l.quantity, 0);
  const q = h('input', { id: 'q', type: 'search', placeholder: 'Search Kestrel', 'aria-label': 'Search Kestrel' });
  document.getElementById('bar').replaceChildren(
    h('a', { class: 'brand', href: '#/' }, 'Kestrel'),
    h('nav', { 'aria-label': 'Account' },
      h('a', { href: '#/offers' }, 'Offers'), h('a', { href: '#/orders' }, 'Orders'), h('a', { href: '#/saved' }, 'Saved'),
      h('a', { href: '#/compare' }, `Compare (${state().compare.length})`),
      h('a', { href: '#/basket', class: 'basketlink' }, sign('basket'), `Basket (${count})`)),
    h('form', { role: 'search', onsubmit: (e) => { e.preventDefault(); go(`#/search?q=${encodeURIComponent(q.value)}`); } }, q, h('button', { type: 'submit' }, 'Search')));
}

// every page gets the bar and, once, what has just happened
const page = (make) => (rest, query) => {
  bar();
  const content = make(rest, query);
  const said = notice && h('p', { class: 'notice', role: 'status' }, notice);
  notice = null;
  return [said, content];
};

redraw = router(main, Object.fromEntries(Object.entries({
  '': home, category, search, product: productPage, compare, basket, checkout, orders: orderList, order: orderPage, offers, saved,
}).map(([name, make]) => [name, page(make)])));
cookieNotice();
addEventListener('hashchange', newsletter);
newsletter();
