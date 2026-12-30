// A few helpers for building pages. Text always goes in as text, never as markup.
export function h(tag, props, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props ?? {})) {
    if (value === undefined || value === null || value === false) continue;
    if (key.startsWith('on')) node.addEventListener(key.slice(2), value);
    else if (key === 'value') node.value = value;
    else node.setAttribute(key, value === true ? '' : value);
  }
  node.append(...children.flat(Infinity).filter((c) => c !== null && c !== undefined && c !== false));
  return node;
}

const SIGNS = {
  basket: 'M5 8h14l-1.5 11h-11zM9 8V6a3 3 0 0 1 6 0v2',
  heart: 'M12 20S4 15 4 9.5A4 4 0 0 1 12 7a4 4 0 0 1 8 2.5C20 15 12 20 12 20z',
  scales: 'M12 4v16M6 7h12M6 7l-3 7h6zM18 7l-3 7h6zM8 20h8',
  swap: 'M7 4v14M7 18l-3-3M7 18l3-3M17 20V6M17 6l-3 3M17 6l3 3',
  flag: 'M6 21V4M6 4h11l-2 4 2 4H6',
  list: 'M4 6h16M4 12h16M4 18h16',
  close: 'M6 6l12 12M18 6L6 18',
};

// A sign alone says nothing to whoever cannot see it; the button around it has to, unless it is one of the few that are bad on purpose.
export function sign(name) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('class', 'sign');
  svg.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
  path.setAttribute('d', SIGNS[name]);
  svg.append(path);
  return svg;
}

export const field = (label, control) => h('div', { class: 'field' }, h('label', { for: control.id }, label), control);

export const select = (props, options, chosen) => {
  const node = h('select', props, options.map(([value, text]) => h('option', { value }, text)));
  node.value = chosen;
  return node;
};

export const radios = (legend, name, options, chosen, onchange) =>
  h('fieldset', null, h('legend', null, legend), options.map(([value, text, disabled]) =>
    h('label', { class: 'choice' }, h('input', { type: 'radio', name, value, checked: value === chosen, disabled, onchange: () => onchange?.(value) }), h('span', null, text))));

export const errors = (list) =>
  list.length ? h('div', { class: 'errors', role: 'alert' }, h('h2', null, 'Please correct this'), h('ul', null, list.map((e) => h('li', null, e)))) : null;

export const json = async (path) => {
  const response = await fetch(path);
  if (!response.ok) throw new Error(`${path}: ${response.status}`);
  return response.json();
};

export function foot() {
  document.body.append(h('footer', { class: 'testfoot' }, 'This is a test page of a benchmark. Nothing can be bought here, and nothing leaves your browser.'));
}

// Pages within a place are told apart by what stands after #. `routes` maps the first word to a function that returns the content.
export function router(main, routes) {
  const show = async () => {
    const [path, query = ''] = location.hash.replace(/^#\/?/, '').split('?');
    const [name, ...rest] = path.split('/').map(decodeURIComponent);
    const route = routes[name] ?? routes[''];
    const content = await route(rest, new URLSearchParams(query));
    main.replaceChildren(...[content].flat(Infinity).filter(Boolean));
  };
  addEventListener('hashchange', async () => {
    await show();
    scrollTo(0, 0);
    main.focus({ preventScroll: true });
  });
  // Safari brings back a whole old page with "back"; it has to show what is stored now.
  addEventListener('pageshow', (event) => event.persisted && show());
  foot();
  show();
  return show;
}

export const go = (hash) => {
  if (location.hash === hash) dispatchEvent(new HashChangeEvent('hashchange'));
  else location.hash = hash;
};
