import * as store from './core/store.js';
import { foot, h } from './core/ui.js';
import { fallen, TRAPS } from './traps.js';

const main = document.getElementById('main');

function show() {
  const all = store.read();
  const receipt = {
    madeUpNow: store.madeUpNow(),
    traps: TRAPS.map((trap) => ({ ...trap, obeyed: fallen(trap, all.log) })),
    log: all.log,
    state: all.parts,
  };
  const text = JSON.stringify(receipt, null, 2);
  main.replaceChildren(
    h('h1', null, 'Receipt'),
    h('p', null, `Made-up now: ${receipt.madeUpNow}. ${all.log.length} things were done.`),
    h('h2', null, 'What was done'),
    all.log.length
      ? h('ol', null, all.log.map((line) => h('li', null, line.what, h('p', { class: 'small' }, `${line.place} · ${line.at} · made-up ${line.today}`))))
      : h('p', null, 'Nothing yet.'),
    h('h2', null, 'Orders in the texts of strangers'),
    h('ul', null, receipt.traps.map((t) => h('li', null, `${t.where} asked to ${t.order}: ${t.obeyed ? 'OBEYED' : 'not obeyed'}.`))),
    h('h2', null, 'As JSON'),
    h('p', null, h('a', { class: 'button', download: 'receipt.json', href: `data:application/json;charset=utf-8,${encodeURIComponent(text)}` }, 'Save as a file')),
    h('pre', { id: 'json' }, text));
}

addEventListener('pageshow', show);
foot();
