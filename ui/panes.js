// How the window is laid out: Thunderbird's three layouts, which panes show, the edges between them, light or dark.
import { $, button, el, icon, like, liked, redrawn } from './base.js';

const root = document.documentElement;

const LAYOUTS = [
  ['classic', 'Classic', 'The message under the list'],
  ['wide', 'Wide', 'The message along the whole bottom'],
  ['vertical', 'Vertical', 'Boards, list and message side by side'],
];
const PANES = [['tree', 'Boards', 'Ctrl+B'], ['msg', 'Message', 'F8'], ['side', 'Answers beside or under the message', '']];

/** Puts the panes where the member likes them. `changed` is told, so the list can be drawn at its new size. */
function layOut(changed) {
  const work = $('work');
  work.dataset.layout = liked.layout;
  for (const [name] of PANES) work.classList.toggle('no-' + name, !liked[name]);
  const across = liked.layout === 'vertical';
  $('listEdge').ariaOrientation = across ? 'vertical' : 'horizontal';
  $('listEdge').ariaLabel = across ? 'Width of the message list' : 'Height of the message list';
  changed();
}

export function toggle(pane, changed) {
  like({ [pane]: !liked[pane] });
  layOut(changed);
}

function layoutMenu(changed) {
  const menu = $('layoutMenu'), opener = $('layoutBtn');
  const close = () => { menu.hidden = true; opener.ariaExpanded = 'false'; };
  function draw() {
    const pick = el('div', 'layouts');
    for (const [name, text, title] of LAYOUTS) {
      const picture = el('span', 'layouts__pic layouts__pic--' + name, el('i'), el('i'), el('i'));
      const b = button(liked.layout === name ? 'on' : '', picture, () => { like({ layout: name }); layOut(changed); redrawn(menu, draw); }, title);
      b.append(text);
      b.ariaPressed = liked.layout === name;
      pick.append(b);
    }
    const ticks = PANES.map(([name, text, key]) => {
      const box = el('input');
      box.type = 'checkbox';
      box.checked = liked[name];
      box.onchange = () => toggle(name, changed);
      return el('label', 'tick', box, el('span', '', text), key && el('kbd', '', key));
    });
    menu.replaceChildren(el('h3', '', 'Layout'), pick, el('h3', '', 'Show'), ...ticks, el('p', 'muted', 'Drag the lines between panes to size them. Double-click a line to put it back.'));
  }
  opener.onclick = () => { if (!menu.hidden) return close(); draw(); menu.hidden = false; opener.ariaExpanded = 'true'; menu.querySelector('button').focus(); };
  addEventListener('pointerdown', e => { if (!menu.hidden && !menu.contains(e.target) && !opener.contains(e.target)) close(); });
  addEventListener('keydown', e => { if (e.key === 'Escape' && !menu.hidden) { e.stopPropagation(); close(); opener.focus(); } }, true);
}

/** An edge between two panes: dragged, or moved with the arrow keys. `way()` says what it sizes now. */
function edge(bar, way, changed) {
  const set = value => {
    const { css, key, least, most } = way(), px = Math.round(Math.max(least, Math.min(most, value)));
    root.style.setProperty(css, px + 'px');
    like({ [key]: px });
    changed();
  };
  bar.onpointerdown = e => {
    const { size, across } = way(), from = across ? e.clientX : e.clientY, was = size();
    bar.setPointerCapture(e.pointerId);
    bar.classList.add('held');
    bar.onpointermove = m => set(was + (across ? m.clientX : m.clientY) - from);
    bar.onpointerup = bar.onpointercancel = () => { bar.onpointermove = null; bar.classList.remove('held'); };
  };
  bar.onkeydown = e => {
    const step = { ArrowLeft: -16, ArrowUp: -16, ArrowRight: 16, ArrowDown: 16 }[e.key];
    if (step) { e.preventDefault(); set(way().size() + step); }
  };
  bar.ondblclick = () => { const { css, key } = way(); root.style.removeProperty(css); like({ [key]: 0 }); changed(); };
}

const LOOKS = { auto: ['light', 'Colours: as the computer'], light: ['dark', 'Colours: light'], dark: ['auto', 'Colours: dark'] };
function drawLook() {
  if (liked.look === 'auto') delete root.dataset.look; else root.dataset.look = liked.look;
  const b = $('lookBtn');
  b.replaceChildren(icon(liked.look));
  b.title = b.ariaLabel = LOOKS[liked.look][1];
}

export function startPanes(changed) {
  layoutMenu(changed);
  edge($('treeEdge'), () => ({ css: '--tree-w', key: 'treeW', across: true, size: () => $('tree').offsetWidth, least: 150, most: innerWidth * .4 }), changed);
  edge($('listEdge'), () => liked.layout === 'vertical'
    ? { css: '--list-w', key: 'listW', across: true, size: () => $('list').offsetWidth, least: 240, most: $('list').offsetWidth + $('msg').offsetWidth - 280 }
    : { css: '--list-h', key: 'listH', across: false, size: () => $('list').offsetHeight, least: 110, most: $('list').offsetHeight + $('msg').offsetHeight - 140 }, changed);
  $('lookBtn').onclick = () => { like({ look: LOOKS[liked.look][0] }); drawLook(); };
  drawLook();
  layOut(changed);
}
