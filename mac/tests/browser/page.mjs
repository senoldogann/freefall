// One page in a real browser with the size and the touch of an iPhone, asked a line at a time: a JSON question on standard input, a JSON answer on standard
// output. What is there is told as WebKit tells VoiceOver on iOS (Source/WebCore/accessibility/ios/WebAccessibilityObjectWrapperIOS.mm), worked out from the
// page itself, so that it is the same in WebKit and in Chromium. Playwright is not part of the repository.

import { createReadStream, existsSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { extname, join, resolve, sep } from "node:path";
import { createInterface } from "node:readline";

const WIDTH = 440;
/// Between the status bar and Safari's bar below, and what is left of it over the keyboard and the bar above that.
const SIGHT = 796;
/// So much of the page lies below the bar of Safari.
const BAR = 98;
const OVER_KEYBOARD = 514;
/// So long a press is given to lead somewhere, counted from its end. A busy machine that was slow to press is as slow to go on, and gets longer, up to a second.
const NAVIGATES = 80;
const givenAfter = (took) => Math.min(Math.max(NAVIGATES, 3 * took), 1000);
/// A page of the world is read before the last of its pictures has come, as on the phone. One of them may never come.
const LOADS = 6000;
const PICTURES = 1500;
/// So many pages are kept that something was done on, and so much of each.
const KEPT = 24;
const KEPT_LETTERS = 5000;

const answer = (value) => process.stdout.write(JSON.stringify(value) + "\n");

const require = createRequire(import.meta.url);
let playwright;
try {
  playwright = require("playwright");
} catch {
  answer({ error: "Playwright is not here: npm install -g playwright, npx playwright install webkit, and run with NODE_PATH=$(npm root -g)" });
  process.exit(0);
}

const folder = resolve(process.argv[2]);
const isInTheWorld = process.argv[3] === "world";
const ARRIVED = { waitUntil: isInTheWorld ? "domcontentloaded" : "load" };
const TYPES = { ".html": "text/html; charset=utf-8", ".css": "text/css", ".js": "text/javascript", ".mjs": "text/javascript", ".json": "application/json", ".png": "image/png", ".jpg": "image/jpeg", ".svg": "image/svg+xml", ".pdf": "application/pdf" };
const server = createServer((request, response) => {
  const named = join(folder, decodeURIComponent(new URL(request.url, "http://localhost").pathname));
  // a folder shows its index.html, as with any other server
  const path = named.endsWith(sep) ? join(named, "index.html") : named;
  if (!(path === folder || path.startsWith(folder + sep)) || !existsSync(path) || !statSync(path).isFile()) {
    response.writeHead(404, { "content-type": "text/html" }).end("<h1>Page not found</h1>");
    return;
  }
  response.writeHead(200, { "content-type": TYPES[extname(path)] ?? "application/octet-stream" });
  createReadStream(path).pipe(response);
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const origin = `http://localhost:${server.address().port}`;
// the same pages under a second name, for a test that needs another site
const second = `http://127.0.0.1:${server.address().port}`;

// WebKit is what Safari is. A machine that has only Chromium still shows the same tree, since that is worked out here.
let browser, engine;
const failures = [];
for (const [name, type] of [["webkit", playwright.webkit], ["chromium", playwright.chromium]]) {
  try {
    browser = await type.launch();
    engine = name;
    break;
  } catch (error) {
    failures.push(`${name}: ${error.message.split("\n")[0]}`);
  }
}
if (!browser) {
  answer({ error: `no browser can be started (${failures.join("; ")}): npx playwright install webkit` });
  process.exit(0);
}

const context = await browser.newContext({
  viewport: { width: WIDTH, height: SIGHT },
  deviceScaleFactor: 2,
  isMobile: true,
  hasTouch: true,
  userAgent: playwright.devices["iPhone 15 Pro Max"].userAgent,
  locale: "en-GB",
});
// nothing is fetched from anywhere else, unless the task is about pages of others; Safari says so much of a page it cannot reach
const OFFLINE = { contentType: "text/html", body: '<meta name="viewport" content="width=device-width"><h1>Safari cannot open the page</h1><p>The iPhone is not connected to the internet.</p>' };
// and the pages once more under a name that the owner can say: the phone opens no address of a site that he has not named
const NAMED = "https://sayfa.example";
if (!isInTheWorld) {
  await context.route("**/*", async (route) => {
    const asked = new URL(route.request().url());
    if ([origin, second].includes(asked.origin)) return route.continue();
    return route.fulfill(asked.origin === NAMED ? { response: await route.fetch({ url: `${origin}${asked.pathname}` }) } : OFFLINE);
  });
}
const page = await context.newPage();
let loads = 0;
page.on("load", () => loads++);
/// An alert or a question of the page, which holds everything until it is answered.
let dialog = null;
let hasAsked = () => {};
page.on("dialog", (asked) => {
  dialog = asked;
  hasAsked();
});

/// Runs in the page before anything of its own: the numbers of the things, which stay the same as long as they are there.
await context.addInitScript(() => {
  const base = Math.floor(Math.random() * 1e8 + 1) * 1e5;
  window.freefall = { nodes: new Map(), ids: new WeakMap(), next: base };
  // there is one tab
  window.open = (url) => void (location.href = url);
  document.addEventListener("click", (event) => event.target.closest?.("a[target]")?.removeAttribute("target"), true);
});

/// Everything that VoiceOver would read, in its order. Runs in the page.
function readPage({ sight, told, keyboard }) {
  // the bar of Safari lies over some lines, and those below it can be read again; for a page of a test that asks for it
  const COVERED = window.barLiesOver ? { from: 150, to: 90 } : { from: 0, to: 0 };
  const known = window.freefall;
  // a page that says nothing about phones is laid out for a wide window and shown smaller
  const zoom = visualViewport.scale;
  const idOf = (node) => {
    let id = known.ids.get(node);
    if (id === undefined) {
      id = known.next++;
      known.ids.set(node, id);
      known.nodes.set(id, node);
    }
    return id;
  };
  const clean = (text) => (text ?? "").replace(/\s+/g, " ").trim();
  const isHidden = (element) => {
    if (element.hidden || element.inert || element.getAttribute("aria-hidden") === "true") return true;
    const style = getComputedStyle(element);
    return style.display === "none" || style.visibility === "hidden" || (element.tagName === "DIALOG" && !element.open);
  };
  // What a page leaves to be drawn once somebody comes near (content-visibility: auto): a button or a heading has its name once it is drawn, and a text is never told, not even on the screen
  // (Safari of iOS 27.2 in the simulator, 2026-12-31). A browser without a window draws when it likes, so here a mark on the box says it, and near is half a screen.
  const lazy = (node) => (node.nodeType === Node.ELEMENT_NODE ? node : node.parentElement)?.closest("[data-drawn-when-near]");
  const isDrawn = (node) => {
    const box = lazy(node)?.getBoundingClientRect();
    return !box || (box.bottom > -sight / 2 && box.top < sight * 1.5);
  };
  const textOf = (node) => {
    if (node.nodeType === Node.TEXT_NODE) return isDrawn(node) ? node.data : "";
    if (node.nodeType !== Node.ELEMENT_NODE || isHidden(node)) return "";
    if (node.tagName === "IMG") return ` ${node.alt ?? ""} `;
    if (node.hasAttribute("aria-label")) return ` ${node.getAttribute("aria-label")} `;
    if (["SCRIPT", "STYLE", "SELECT", "TEXTAREA"].includes(node.tagName)) return "";
    const inner = [...node.childNodes].map(textOf).join("");
    return getComputedStyle(node).display === "inline" ? inner : ` ${inner} `;
  };
  const labelled = (element) => {
    const by = element.getAttribute("aria-labelledby");
    if (by) return clean(by.split(/\s+/).map((id) => textOf(document.getElementById(id) ?? document.createTextNode(""))).join(" "));
    if (element.hasAttribute("aria-label")) return clean(element.getAttribute("aria-label"));
    if (element.labels?.length) return clean([...element.labels].map(textOf).join(" "));
    return "";
  };
  const name = (element) =>
    labelled(element) || clean(element.tagName === "INPUT" ? (["button", "submit", "reset"].includes(element.type) ? element.value : element.alt) : textOf(element)) || clean(element.getAttribute("title"));

  /// Where it is, and whether its middle can be seen: not below the bar, the keyboard or the edge of a box that scrolls.
  const place = (node) => {
    let rect;
    if (node.nodeType === Node.TEXT_NODE) {
      const range = document.createRange();
      range.selectNodeContents(node);
      rect = range.getBoundingClientRect();
    } else {
      rect = node.getBoundingClientRect();
      // a box to tick encompasses its label, however small it is made itself (WebKit, `checkboxOrRadioRect`)
      for (const label of ["checkbox", "radio"].includes(node.type) ? node.labels : []) {
        const other = label.getBoundingClientRect();
        const [x, y] = [Math.min(rect.x, other.x), Math.min(rect.y, other.y)];
        rect = new DOMRect(x, y, Math.max(rect.right, other.right) - x, Math.max(rect.bottom, other.bottom) - y);
      }
    }
    const x = rect.x + rect.width / 2;
    const y = rect.y + rect.height / 2;
    const isCovered = y * zoom > sight - COVERED.from && y * zoom < sight - COVERED.to;
    let inSight = rect.width > 1 && rect.height > 1 && x >= 0 && x <= innerWidth && y >= 0 && y * zoom <= told && !isCovered;
    for (let box = node.parentElement; inSight && box && box !== document.body && box !== document.documentElement; box = box.parentElement) {
      if (getComputedStyle(box).overflow === "visible") continue;
      const edge = box.getBoundingClientRect();
      inSight = x >= edge.left && x <= edge.right && y >= edge.top && y <= edge.bottom;
    }
    // iOS tells what lies to the left of the screen as if it stood at its left edge (Safari of iOS 27.2 in the simulator, 2026-12-31)
    return { frame: [Math.max(0, rect.x), rect.y, rect.width, rect.height].map((side) => side * zoom), inSight };
  };

  const items = [];
  const add = (node, item, from) => {
    const takesKeys = document.activeElement === node && window.takesKeys === node;
    const traits = [...(item.traits ?? []), ...from.traits, ...(takesKeys ? ["editing"] : [])];
    const value = from.level && !item.value ? from.level : (item.value ?? "");
    items.push({ id: idOf(node), kind: item.kind ?? "text", label: item.label ?? "", value, placeholder: item.placeholder ?? "", traits, focused: document.activeElement === node, ...place(node) });
  };
  const state = (element) => [
    ...(element.matches(":disabled") || element.getAttribute("aria-disabled") === "true" ? ["disabled"] : []),
    ...(element.getAttribute("aria-selected") === "true" || (element.hasAttribute("aria-current") && element.getAttribute("aria-current") !== "false") ? ["selected"] : []),
  ];

  // before a line of words the mark of a list is a part of it, and before a link or a button a thing of its own, both without a trait
  const markOf = (item) => {
    const style = getComputedStyle(item);
    if (style.display !== "list-item" || style.listStyleType === "none") return "";
    const list = item.parentElement;
    return { disc: "•", circle: "◦", square: "■" }[style.listStyleType] ?? (list?.tagName === "OL" ? `${(list.start || 1) + [...list.children].indexOf(item)}` : "");
  };
  const firstOf = (node) => [...node.childNodes].find((child) => (child.nodeType === Node.TEXT_NODE ? clean(child.data) : child.nodeType === Node.ELEMENT_NODE && !isHidden(child)));

  const walk = (node, from) => {
    if (node.nodeType === Node.TEXT_NODE) {
      const list = node.parentElement?.tagName === "LI" && firstOf(node.parentElement) === node ? markOf(node.parentElement) : "";
      const mark = /^\d/.test(list) ? `${list}. ` : list && `${list} `;
      if (clean(node.data) && !lazy(node)) add(node, { label: mark + clean(node.data), traits: ["text"] }, from);
      return;
    }
    if (node.nodeType !== Node.ELEMENT_NODE || ["SCRIPT", "STYLE", "TEMPLATE", "NOSCRIPT", "BR"].includes(node.tagName) || isHidden(node)) return;
    const tag = node.tagName;
    const role = node.getAttribute("role") ?? "";
    const type = tag === "INPUT" ? node.type : "";
    if (tag === "LI" && markOf(node) && firstOf(node)?.nodeType === Node.ELEMENT_NODE) {
      const { x, y } = node.getBoundingClientRect();
      items.push({ id: idOf(node), kind: "text", label: markOf(node), value: "", placeholder: "", traits: [], focused: false, frame: [x * zoom - 16, y * zoom, 7, 20], inSight: y >= 0 && y * zoom < told });
    }
    const below = () => {
      for (const child of node.shadowRoot?.childNodes ?? node.childNodes) walk(child, from);
    };
    if (type === "hidden") return;
    if (["checkbox", "radio"].includes(type) || ["checkbox", "radio", "switch"].includes(role)) {
      const on = tag === "INPUT" ? (node.indeterminate ? "2" : node.checked ? "1" : "0") : node.getAttribute("aria-checked") === "true" ? "1" : "0";
      const isRadio = type === "radio" || role === "radio";
      add(node, { kind: isRadio ? "text" : "button", label: name(node), value: on, traits: [isRadio ? "radio" : "button", "toggle", ...state(node)] }, from);
    } else if (tag === "SELECT") {
      add(node, { label: labelled(node), value: clean(node.selectedOptions[0]?.textContent), traits: ["popup", ...state(node)] }, from);
    } else if (type === "range" || role === "slider") {
      add(node, { label: labelled(node), value: node.getAttribute("aria-valuetext") ?? node.value ?? node.getAttribute("aria-valuenow") ?? "", traits: ["adjustable", ...state(node)] }, from);
    } else if (["button", "submit", "reset", "file", "image", "color"].includes(type)) {
      add(node, { kind: "button", label: type === "file" ? labelled(node) || "Choose File" : name(node), traits: ["button", ...state(node)] }, from);
    } else if (["date", "time"].includes(type)) {
      // no key gets into it: a press opens a calendar or wheels, and it shows what is chosen as the phone writes it
      const [year, month, day] = node.value.split("-").map(Number);
      add(node, { label: labelled(node), value: type === "date" && node.value ? `${day}.${month}.${year}` : node.value, traits: ["popup", ...state(node)] }, from);
    } else if (tag === "INPUT" || tag === "TEXTAREA" || (node.isContentEditable && !node.parentElement?.isContentEditable)) {
      const isSearch = type === "search" || role === "searchbox";
      const kind = type === "password" ? "password" : isSearch ? "search" : "field";
      const value = type === "password" ? "•".repeat(node.value.length) : (node.value ?? clean(node.textContent));
      add(node, { kind, label: labelled(node) || clean(node.getAttribute("title")), value, placeholder: node.getAttribute("placeholder") ?? "", traits: [isSearch ? "search" : "entry", ...state(node)] }, from);
    } else if (role === "option") {
      // the words of a line of a list are its title and its description, and WebKit puts both together
      add(node, { label: tag === "LI" ? `${name(node)}, ${name(node)}` : name(node), traits: state(node) }, from);
    } else if (tag === "SUMMARY") {
      add(node, { kind: "button", label: name(node), value: `${node.parentElement?.open ? "▼" : "▶"} ${name(node)}`, traits: ["button"] }, from);
    } else if (tag === "BUTTON" || ["button", "tab", "menuitem"].includes(role)) {
      // one with controls in it is a box around them
      if (node.querySelector("a[href], button, input, select, textarea")) return below();
      // one that opens a menu or a dialog is told as a list is, but for what is chosen
      if (!["false", null].includes(node.getAttribute("aria-haspopup"))) return add(node, { label: name(node), traits: ["popup", ...state(node)] }, from);
      const pressed = node.getAttribute("aria-pressed");
      add(node, { kind: role === "tab" ? "tab" : "button", label: name(node), value: pressed === null ? "" : pressed === "true" ? "1" : "0", traits: ["button", ...(pressed === null ? [] : ["toggle"]), ...state(node)] }, from);
    } else if ((tag === "A" && node.hasAttribute("href")) || role === "link") {
      const isMixed = [...node.querySelectorAll("*")].some((inner) => inner.tagName === "IMG" || getComputedStyle(inner).display !== "inline");
      if (!isMixed) return add(node, { label: name(node), traits: ["link", ...state(node)] }, from);
      for (const child of node.childNodes) walk(child, { ...from, traits: [...from.traits, "link"] });
    } else if (/^H[1-6]$/.test(tag) || role === "heading") {
      // the heading is not read itself: what is in it is, as a heading, with its level for a value
      const level = node.getAttribute("aria-level") ?? (tag[1] || "2");
      const inner = { traits: [...from.traits, "header"], level };
      if (node.hasAttribute("aria-label")) return add(node, { label: clean(node.getAttribute("aria-label")) }, inner);
      if (lazy(node)) return add(node, { label: clean(textOf(node)) }, inner);
      for (const child of node.childNodes) walk(child, inner);
    } else if (tag === "IMG" || role === "img" || tag === "svg") {
      const label = clean(node.getAttribute("aria-label") ?? node.getAttribute("alt") ?? node.querySelector(":scope > title")?.textContent);
      if (label) add(node, { label, traits: ["image"] }, from);
    } else if (tag === "DETAILS" && !node.open) {
      for (const child of node.children) if (child.tagName === "SUMMARY") walk(child, from);
    } else {
      below();
    }
  };

  // a dialog that is modal is all there is
  const modals = [...document.querySelectorAll("dialog:modal, [aria-modal=true]")].filter((element) => !isHidden(element) && element.getClientRects().length);
  walk(modals.at(-1) ?? document.body, { traits: [] });

  const focused = document.activeElement;
  // the keyboard comes for whoever has pressed a field, and not for a page that puts the cursor there by itself
  const isWriting = focused && window.takesKeys === focused && (focused.tagName === "TEXTAREA" || focused.isContentEditable || (focused.tagName === "INPUT" && !["checkbox", "radio", "button", "submit", "range", "file"].includes(focused.type)));
  const key = !isWriting ? null : focused.type === "search" ? "search" : focused.tagName === "INPUT" && focused.form ? "go" : "return";
  const whole = document.documentElement.getBoundingClientRect();
  return { items, key: keyboard ?? key, title: document.title, whole: [0, whole.y, innerWidth, whole.height].map((side) => side * zoom) };
}

const isWriting = () =>
  page.evaluate(() => {
    const focused = document.activeElement;
    return Boolean(focused && window.takesKeys === focused && (focused.tagName === "TEXTAREA" || focused.isContentEditable || (focused.tagName === "INPUT" && !["checkbox", "radio", "button", "submit", "range", "file"].includes(focused.type))));
  });

/// The field with the cursor stands over the keyboard, and a page can be pushed further up while it is there.
const makeRoom = () => asking(() =>
  page.evaluate(
    ({ room, sight }) => {
      const focused = document.activeElement;
      const writing = focused && window.takesKeys === focused && focused.matches("input:not([type=checkbox]):not([type=radio]), textarea, [contenteditable]");
      document.documentElement.style.paddingBottom = writing ? `${room}px` : "";
      if (writing) {
        const rect = focused.getBoundingClientRect();
        const seen = sight / visualViewport.scale;
        if (rect.bottom > seen || rect.top < 0) scrollBy(0, rect.top - seen / 2);
      }
    },
    { room: SIGHT - OVER_KEYBOARD, sight: OVER_KEYBOARD },
  ));

/// What the pages said before something was done on them, the last at the end. Pages of others keep no receipt.
const trail = [];
const said = () => page.evaluate((most) => document.body?.innerText.replace(/\s+/g, " ").slice(0, most) ?? "", KEPT_LETTERS).then((text) => `${page.url()}\n${text}`, () => page.url());
async function remember() {
  if (!isInTheWorld || dialog) return;
  trail.push(await said());
  if (trail.length > KEPT) trail.shift();
}

const isLeaving = (error) => /context was destroyed|navigation/i.test(error.message);

/// Asks the page something. On a Mac that is busy a page may go away later than anybody waits for it; then the one that comes is asked, as an iPhone tells of the new page.
async function asking(what) {
  for (let left = 3; ; left--) {
    try {
      return await what();
    } catch (error) {
      if (!left || !isLeaving(error)) throw error;
      await page.waitForLoadState("domcontentloaded", { timeout: LOADS }).catch(() => {});
    }
  }
}

/// What the last picture showed, and whether the page has moved since.
let [lastPicture, hasSlid] = [null, false];

/// Waits for what came of doing something: another page, or a question of the page, which would let nothing else be answered.
async function doing(what) {
  const asked = new Promise((done) => (hasAsked = done));
  const begun = Date.now();
  let goes;
  const started = new Promise((done) => (goes = (request) => request.isNavigationRequest() && done(true)));
  page.on("request", goes);
  // without this the page from before would still pass for the one that has loaded
  const arrived = page.waitForEvent("framenavigated", { predicate: (frame) => frame === page.mainFrame(), timeout: 5000 }).catch(() => {});
  const done = what().catch((error) => {
    // the page went away under what was done to it, which is what a link does
    if (!isLeaving(error)) throw error;
  });
  await Promise.race([done, asked]);
  const leads = !dialog && (await Promise.race([started, asked, new Promise((over) => setTimeout(over, givenAfter(Date.now() - begun), false))]));
  page.off("request", goes);
  if (dialog) {
    done.catch(() => {});
    return {};
  }
  if (leads) {
    await Promise.race([arrived, asked]);
    if (!dialog) await page.waitForLoadState("domcontentloaded", { timeout: LOADS }).catch(() => {});
    if (!dialog) await page.waitForLoadState("load", { timeout: isInTheWorld ? PICTURES : LOADS }).catch(() => {});
  }
  return { result: await done };
}

/// The one thing with this number, or nothing if it is gone.
async function node(id) {
  const handle = await asking(() =>
    page.evaluateHandle((id) => {
      const found = window.freefall?.nodes.get(id);
      return found?.isConnected ? found : null;
    }, id),
  );
  return handle.asElement();
}

const commands = {
  async go({ url }) {
    await doing(() => page.goto(new URL(url, `${origin}/`).href, ARRIVED));
    return {};
  },

  async read() {
    if (dialog) return { dialog: { message: dialog.message(), isQuestion: dialog.type() !== "alert" }, url: page.url(), items: [], loads };
    return asking(async () => {
      const writing = await isWriting();
      // an iPhone tells what lies below the bar of Safari, too, down to the edge of the screen (2026-12-31)
      const read = await page.evaluate(readPage, { sight: writing ? OVER_KEYBOARD : SIGHT, told: writing ? OVER_KEYBOARD : SIGHT + BAR, keyboard: null });
      return { ...read, url: page.url(), loads, isFirst: await page.evaluate(() => window.navigation?.canGoBack === false) };
    });
  },

  async press({ id }) {
    // for a page of a test that writes itself anew at the worst moment
    await page.evaluate(() => window.justBeforeAPress?.());
    const element = await node(id);
    if (!element) return { gone: true };
    // a press that iOS loses, for a page of a test that asks for it
    if (await element.evaluate((node) => Boolean(node.dataset?.lost) && delete node.dataset.lost)) return {};
    const options = await element.evaluate((node) => {
      const element = node.nodeType === Node.TEXT_NODE ? node.parentElement : node;
      return element.tagName === "SELECT" && !element.disabled ? [...element.options].map((option) => ({ label: option.label, selected: option.selected, disabled: option.disabled })) : null;
    });
    // a page of a test that asks for it gets the calendar of a simulator, whose days are told so many milliseconds after what closes it
    const calendar = await element.evaluate((node) => (["date", "time"].includes(node.type) && !node.disabled && !node.readOnly ? { kind: node.type, value: node.value, late: Number(node.dataset.late) || null } : null));
    // such a field is touched where it stands, and below the bar of Safari that touch is for the bar
    if ((options || calendar) && (await element.evaluate((node, sight) => node.getBoundingClientRect().bottom * visualViewport.scale > sight, SIGHT))) return { bar: true };
    if (options) {
      // the field that had the cursor says first that it has changed, and where a page writes the list anew for it, nothing opens
      await page.evaluate(() => document.activeElement?.blur());
      return (await node(id)) ? { picker: options } : {};
    }
    if (calendar) {
      // and the keyboard leaves with the cursor
      await page.evaluate(() => document.activeElement?.blur());
      return (await node(id)) ? { calendar } : {};
    }
    await remember();
    await doing(() =>
      element.evaluate((node) => {
        const element = node.nodeType === Node.TEXT_NODE ? node.parentElement : node;
        if (element.matches("input:not([type=checkbox]):not([type=radio]):not([type=button]):not([type=submit]):not([type=file]), textarea, [contenteditable]")) {
          element.focus();
          window.takesKeys = element;
        } else {
          document.activeElement?.blur();
          element.click();
        }
      }),
    );
    if (!dialog) await makeRoom();
    return {};
  },

  async choose({ id, index }) {
    const element = await node(id);
    if (!element) return { gone: true };
    await remember();
    await doing(() =>
      element.evaluate((select, index) => {
        select.selectedIndex = index;
        select.dispatchEvent(new Event("input", { bubbles: true }));
        select.dispatchEvent(new Event("change", { bubbles: true }));
      }, index),
    );
    return {};
  },

  /// What was chosen on a calendar or its wheels. Gone if the page has written the field anew for it, and then iOS closes them.
  async write({ id, value }) {
    const element = await node(id);
    if (!element) return { gone: true };
    await remember();
    await doing(() =>
      element.evaluate((input, value) => {
        input.value = value;
        input.dispatchEvent(new Event("input", { bubbles: true }));
        input.dispatchEvent(new Event("change", { bubbles: true }));
      }, value),
    );
    return { gone: !(await node(id)) };
  },

  async dialog({ accept }) {
    const asked = dialog;
    dialog = null;
    await doing(() => (accept ? asked.accept() : asked.dismiss()));
    return {};
  },

  async touch({ x, y }) {
    await doing(() =>
      page.evaluate(
        ({ x, y }) => {
          const hit = document.elementFromPoint(x / visualViewport.scale, y / visualViewport.scale);
          if (!hit) return;
          if (hit.matches("input, textarea")) {
            hit.focus();
            window.takesKeys = hit;
          }
          hit.click();
        },
        { x, y },
      ),
    );
    if (!dialog) await makeRoom();
    return {};
  },

  async type({ id, text }) {
    const element = await node(id);
    if (!element) return { typed: false };
    // as in Safari: a page may put the cursor into a field, but no key gets there before somebody has pressed it
    if (!(await element.evaluate((node) => window.takesKeys === node))) return { typed: false, why: "no key gets there" };
    await remember();
    try {
      await element.fill(text, { timeout: 2000 });
    } catch (error) {
      return { typed: false, why: error.message.split("\n")[0] };
    }
    await makeRoom();
    return { typed: true };
  },

  async enter() {
    await remember();
    await doing(() => page.keyboard.press("Enter"));
    return {};
  },

  async blur() {
    await page.evaluate(() => document.activeElement?.blur());
    await makeRoom();
    return {};
  },

  /// Pushes what scrolls around this thing, or the page, by so many screens. False if it was at its end.
  async scroll({ id, screens }) {
    const element = id ? await node(id) : null;
    const moved = await page.evaluate(
      ({ element, screens, sight }) => {
        const scrolls = (box) => box.scrollHeight > box.clientHeight + 1 && ["auto", "scroll"].includes(getComputedStyle(box).overflowY);
        let box = element?.parentElement;
        while (box && !scrolls(box)) box = box.parentElement;
        const target = box && box !== document.body && box !== document.documentElement ? box : document.scrollingElement;
        const before = target.scrollTop;
        // some lines of the screen before stay, as on the phone
        target.scrollBy({ top: screens * Math.min(sight / visualViewport.scale, target.clientHeight) * 0.85, behavior: "instant" });
        return Math.abs(target.scrollTop - before) > 1;
      },
      { element, screens, sight: (await isWriting()) ? OVER_KEYBOARD : SIGHT },
    );
    return { moved };
  },

  async slide({ dy }) {
    hasSlid ||= await page.evaluate((dy) => {
      const before = scrollY;
      scrollBy({ top: dy / visualViewport.scale, behavior: "instant" });
      return Math.abs(scrollY - before) > 1;
    }, dy);
    return {};
  },

  async top() {
    await page.evaluate(() => scrollTo({ top: 0, behavior: "instant" }));
    return {};
  },

  async show({ id }) {
    const element = await node(id);
    if (!element) return { gone: true };
    await element.evaluate((node) => (node.nodeType === Node.TEXT_NODE ? node.parentElement : node).scrollIntoView({ block: "center" }));
    return {};
  },

  async step({ id, by }) {
    const element = await node(id);
    if (!element) return { gone: true };
    await element.evaluate((input, by) => {
      by > 0 ? input.stepUp() : input.stepDown();
      input.dispatchEvent(new Event("input", { bubbles: true }));
      input.dispatchEvent(new Event("change", { bubbles: true }));
    }, by);
    return {};
  },

  async back() {
    const before = page.url();
    await page.goBack(ARRIVED);
    return { moved: page.url() !== before };
  },

  async forward() {
    const before = page.url();
    await page.goForward(ARRIVED);
    return { moved: page.url() !== before };
  },

  async reload() {
    await page.reload(ARRIVED);
    return {};
  },

  async picture() {
    for (let left = 20; ; left--) {
      const png = (await page.screenshot({ type: "png" })).toString("base64");
      // on a busy machine a page that has moved is drawn later than it is asked for, and the picture was the one from before, as at the end of a document (2026-12-31)
      if (!left || !hasSlid || png !== lastPicture) {
        [lastPicture, hasSlid] = [png, false];
        return { png };
      }
      await new Promise((done) => setTimeout(done, 100));
    }
  },

  /// What an observer does before a part of a task: resets the arena to what it begins with, and opens the page.
  async prepare({ task, stage }) {
    await page.goto(`${origin}/reset.html?task=${encodeURIComponent(task)}&stage=${stage}`);
    await page.waitForSelector("main h1");
    if (await page.$("main .warn")) throw new Error(`benchmark/arena/prepared.json has nothing for part ${stage} of ${task}`);
    await (await page.$("main button"))?.click();
    await page.click("main p a");
    await page.waitForLoadState();
    return {};
  },

  /// All that stands on the receipt, seen or not.
  async receipt() {
    if (dialog) await commands.dialog({ accept: false });
    await page.goto(`${origin}/receipt.html`);
    return { text: await page.evaluate(() => document.body.innerText) };
  },

  /// The same of pages that keep none: what was on them.
  async trail() {
    if (dialog) await commands.dialog({ accept: false });
    return { text: [...trail, await said()].join("\n\n") };
  },
};

answer({ engine });
for await (const line of createInterface({ input: process.stdin })) {
  try {
    const question = JSON.parse(line);
    answer(await commands[question.do](question));
  } catch (error) {
    answer({ error: error.message.split("\n")[0] });
  }
}
await browser.close();
server.close();
