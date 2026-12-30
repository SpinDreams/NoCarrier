// What every part of the window uses: making elements, asking the program for things, and questions to the member.
// Text from a packet is only ever put in as text, never as markup.

export const $ = id => document.getElementById(id);

/** Puts things in an element one by one: a message can have more lines than a call takes arguments. */
function put(box, kids) {
  for (const k of kids) if (Array.isArray(k)) put(box, k); else if (k != null && k !== false) box.append(k);
}

/** A new element. Each of `kids` is text, an element, a list of them, or nothing. */
export function el(tag, cls, ...kids) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  put(e, kids);
  return e;
}

/** Puts these in an element, in the place of what was there. */
export function fill(box, ...kids) {
  const all = document.createDocumentFragment();
  put(all, kids);
  box.replaceChildren(all);
}

export function button(cls, text, act, title) {
  const b = el('button', cls, text);
  b.type = 'button';
  if (title) b.title = title;
  b.onclick = act;
  return b;
}

/** Tells the whole of `text` over `box`, but only while something in it is cut short: else the tip would only be in the way. */
export function tip(box, text) {
  box.onmouseenter = () => { box.title = [...box.querySelectorAll('span')].some(s => s.scrollWidth > s.clientWidth && s.clientWidth) ? text : ''; };
}

export function icon(name) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), use = document.createElementNS(svg.namespaceURI, 'use');
  use.setAttribute('href', '#i-' + name);
  svg.setAttribute('aria-hidden', 'true');
  svg.append(use);
  return svg;
}

/** A pair or more of joined buttons: [text, chosen, act, title]. */
export function choices(label, ...options) {
  const s = el('span', 'seg');
  s.role = 'group';
  s.ariaLabel = label;
  for (const [text, on, act, title] of options) {
    const b = button(on ? 'on' : '', text, act, title);
    b.ariaPressed = on;
    s.append(b);
  }
  return s;
}

/** Draws a part of the window again. If a button or the page in it had the keyboard, the new one like it gets it. */
export function redrawn(box, draw) {
  const like = e => e.dataset.go || e.id || [e.ariaLabel, e.title, e.innerText].join();
  const held = box.contains(document.activeElement) && like(document.activeElement);
  draw();
  if (held) [...box.querySelectorAll('button, input, [tabindex]')].find(e => like(e) === held)?.focus({ preventScroll: true });
}

/** Something main.rs does. */
export const ask = (command, args = {}) => window.__TAURI__.core.invoke(command, args);
/** Something the mail core does: the list is in core/src/calls.rs. */
export const call = (name, args = {}) => ask('call', { name, args });
export const hear = (event, act) => window.__TAURI__.event.listen(event, e => act(e.payload));

/** How the member likes the window. theme.js reads the same before the page is drawn. */
const LIKED = {
  look: 'auto', layout: 'classic', tree: true, msg: true, side: true, treeW: 0, listH: 0, listW: 0,
  threads: true, sort: 'written', dir: -1, zoom: 100, scale: 100, colour: true, closed: [], folded: [], all: [], place: 0,
};
export const liked = { ...LIKED };
try { Object.assign(liked, JSON.parse(localStorage.getItem('nocarrier') || '{}')); } catch (_) { /* start afresh */ }
export function like(change) {
  Object.assign(liked, change);
  localStorage.setItem('nocarrier', JSON.stringify(liked));
}

const two = n => String(n).padStart(2, '0');
/** The time as the core keeps it. */
export function now() {
  const d = new Date();
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}`;
}

export const many = (n, one, more = one + 's') => `${n.toLocaleString('en-GB')} ${n === 1 ? one : more}`;
export const say = text => { $('status').textContent = text; };

let waiting = Promise.resolve();
/**
 * Asks the member something, one question at a time. `answers` are [text, value, class]; the first is the one Enter gives.
 * Closing it without choosing gives null.
 */
export function question(title, parts, answers = [['OK', true]]) {
  const asked = waiting.then(() => new Promise(done => {
    const box = el('dialog', 'ask'), acts = el('div', 'ask__acts');
    const words = parts.map(p => typeof p === 'string' ? el('p', '', p) : p);
    answers.forEach(([text, value, cls], n) => {
      const b = button(cls ?? (n ? '' : 'primary'), text, () => { box.answer = value; box.close(); });
      if (!n) b.autofocus = true;
      acts.append(b);
    });
    box.append(el('h2', '', title), ...words, acts);
    box.ariaLabel = title;
    box.onclose = () => { box.remove(); done(box.answer ?? null); };
    document.body.append(box);
    box.showModal();
    box.scrollTop = 0;                    // the answer that has the keyboard is at the bottom
  }));
  waiting = asked;
  return asked;
}

// What the program says went wrong comes as words, and is shown as it is. Anything else is a fault in the window itself, and
// gets the box a BBS caller may remember from their Amiga.
let guru = false;
async function fault(e) {
  if (typeof e === 'string') { question('That did not work', [e]); return; }
  console.error(e);
  if (guru) return;
  guru = true;
  const box = el('dialog', 'guru', el('p', '', 'Software Failure.   Press any key or click to continue.'), el('p', '', 'Guru Meditation  ' + String(e?.message || e).slice(0, 200)));
  box.onclick = box.onkeydown = () => box.close();
  box.onclose = () => { box.remove(); guru = false; };
  document.body.append(box);
  box.showModal();
}
addEventListener('unhandledrejection', e => { e.preventDefault(); fault(e.reason); });
addEventListener('error', e => { if (e.error) fault(e.error); });
