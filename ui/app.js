// The boards, the message list and the message, and what the keys and buttons do. Writing and the outbox are in letters.js.
import { $, ask, button, call, choices, el, fill, hear, icon, like, liked, many, question, redrawn, say, tip } from './base.js';
import { addresses, areasIn, areaTree, arrange, guides, hits, kind, long, paragraphs, short, withFolded } from './mail.js';
import { startPanes, toggle } from './panes.js';
import { askDisconnect, byFtp, connectBoard, connected, disconnect, firstCall, getAndSend, lineOf, onLine, startLine } from './line.js';
import { closeLetter, drawLetter, isBusy, isWriting, leaveWriting, LETTERS, letterActs, posted, saveReplies, startLetters, TAGLINES, write, writeNew } from './letters.js';

/** What the window shows now. `view` is { kind: 'area', id }, { kind: 'find', words, scope, near },
 *  { kind: 'mine' | 'starred' }, { kind: 'pages', id } for what a board says itself, or { kind: 'draft' | 'outbox' | 'sent' }.
 *  `open` is the row the keyboard is on, `picked` all that are chosen, and `anchor` where a choice with Shift starts. */
export const S = { boards: [], counts: { mine: 0 }, areas: new Map(), letters: [], view: null, rows: [], entries: [], open: null, picked: new Set(), anchor: null, message: null, shut: new Set(), removing: false };

const YEAR = new Date().getFullYear();
const COLOURS = ['blue', 'magenta', 'yellow', 'cyan', 'red', 'green'];
const letterOf = board => ([...board.name.replace(/^the\s+/i, '')].find(c => /[\p{L}\p{N}]/u.test(c)) || '?').toUpperCase();
const colourOf = board => 'c-' + COLOURS[board.id % COLOURS.length];
export const tile = board => el('span', 'tile ' + colourOf(board), letterOf(board));
export const where = area => { const a = S.areas.get(area); return a ? `${a.name}, ${a.board.name}` : ''; };
export const textOf = message => message.drawn.rows.map(row => row.map(s => s.t).join('')).join('\n');
const isLetters = view => !!view && view.kind in LETTERS;
/** Lists gathered from every board. */
const GATHERED = { mine: 'Mail to you', starred: 'Starred', find: 'Found' };
/** Whether the member has a message in front of them, and not only the list. */
const inSight = () => liked.msg || $('work').classList.contains('over');

/** Gives the keyboard to the list, or to the message over it, when what had it is gone. */
function toList() {
  if (document.activeElement === document.body && !isWriting()) ($('work').classList.contains('over') ? $('page') : $('rows'))?.focus();
}

// ---- the boards ----------------------------------------------------------------------------------------------------

export async function reload() {
  [S.boards, S.letters, S.counts] = await Promise.all([call('boards'), call('letters'), call('counts')]);
  nameApart(S.boards);
  for (const b of S.boards) {
    b.tree = areaTree(b.areas.filter(a => !isMail(a)));
    b.areas = [...b.areas.filter(isMail), ...areasIn(b.tree)];         // so the next unread one is the next one down
  }
  S.areas = new Map(S.boards.flatMap(b => b.areas.map(a => [a.id, Object.assign(a, { board: b })])));
  near = { area: null, rows: [] };
  if (!S.boards.length || (S.view?.kind === 'area' && !S.areas.has(S.view.id)) || (S.view?.kind === 'pages' && !boardOf(S.view.id)))
    Object.assign(S, { view: null, rows: [], entries: [], open: null, picked: new Set(), anchor: null, message: null });
  $('start').hidden = S.boards.length > 0;
  $('work').classList.toggle('starting', !S.boards.length);
  drawTree();
  drawTools();
}

/** Two boards that have one name get who the member or the SysOp is there after it, or a number. `own` is the name without that. */
function nameApart(boards) {
  const twins = boards.map(b => boards.filter(x => x !== b && same(x.name, b.name)));
  const names = boards.map((b, n) => {
    const by = ['member', 'sysop'].find(k => b[k].trim() && twins[n].every(x => !same(x[k], b[k])));
    return twins[n].length ? `${b.name} (${by ? b[by] : b.id})` : b.name;
  });
  boards.forEach((b, n) => { b.own = b.name; b.name = names[n]; });
}

const unread = board => board.areas.reduce((n, a) => n + a.unread, 0);

const isMail = area => area.posts === 'private';

/** Whether an area is in the tree: it has something in it, or is being read, or the member asked for all. */
const shown = area => area.total > 0 || liked.all.includes(area.board.id) || (S.view?.kind === 'area' && S.view.id === area.id);

const same = (a, b) => a.trim().toLowerCase() === b.trim().toLowerCase();
const swap = (list, id) => list.includes(id) ? list.filter(x => x !== id) : [...list, id];

const drawTree = () => redrawn($('tree'), () => {
  const tree = $('tree'), at = tree.scrollTop;
  tree.replaceChildren();
  /** What a board has besides its areas for all, with a sign before it. */
  const special = (name, line) => { line.prepend(icon(name)); return line; };
  const item = (cls, go, name, n, current, act, ...before) => {
    const b = el('button', 'tree__item' + cls, ...before, el('span', 'tree__name', name), n ? el('span', 'count', n.toLocaleString('en-GB')) : null);
    b.type = 'button';
    tip(b, name);
    b.dataset.go = go;
    if (current) b.setAttribute('aria-current', 'true');
    b.onclick = async e => { await act(); if (e.detail) $('rows').focus(); };        // by mouse: the arrows then move in the list
    return b;
  };
  const line = (a, name = a.name, n = a.unread) => item(n ? ' new' : '', 'a' + a.id, name, n, S.view?.kind === 'area' && S.view.id === a.id, () => showArea(a.id));
  /** Branches of a board's tree, as far as there is something in them. */
  const branches = (board, nodes, deep) => nodes.filter(node => areasIn([node]).some(shown)).flatMap(node => {
    const inside = areasIn(node.kids), key = `${board.id}\t${node.key}`, shut = liked.folded.includes(key);
    const n = (node.area?.unread || 0) + (shut ? inside.reduce((n, a) => n + a.unread, 0) : 0);
    if (!inside.some(shown)) { const one = line(node.area, node.name, n); one.style.setProperty('--deep', deep); return [one]; }
    const turn = () => { like({ folded: swap(liked.folded, key) }); drawTree(); };
    const fold = button('fold', '', turn), b = node.area ? line(node.area, node.name, n) : item(n ? ' new' : '', 'n' + key, node.name, n, false, turn);
    fold.dataset.go = 'f' + key;
    fold.ariaExpanded = !shut;
    fold.ariaLabel = `Areas in ${node.name}`;
    if (!node.area) {                                                     // all of it folds: one stop for the keyboard is enough
      b.onclick = turn;
      b.ariaExpanded = !shut;
      fold.tabIndex = -1;
      fold.ariaHidden = true;
    }
    const folder = el('div', 'tree__folder', fold, b);
    folder.style.setProperty('--deep', deep);
    return [folder, ...(shut ? [] : branches(board, node.kids, Math.min(deep + 1, 6)))];
  });
  const gathered = (kind, n) => item(n ? ' new' : '', kind, GATHERED[kind], n, S.view?.kind === kind, () => show({ kind }), icon(kind === 'mine' ? 'mine' : 'star'));
  tree.append(el('div', 'tree__top', gathered('mine', S.counts.mine), gathered('starred', 0)));
  for (const board of S.boards) {
    const closed = liked.closed.includes(board.id), sum = unread(board);
    const fold = button('fold', '', () => { like({ closed: swap(liked.closed, board.id) }); drawTree(); });
    fold.ariaExpanded = !closed;
    fold.ariaLabel = `Areas of ${board.name}`;
    fold.dataset.go = 'fold' + board.id;
    const cog = button('iconbtn tree__cog', '', () => boardMenu(board), `Settings of ${board.name}`);
    cog.append(icon('cog'));
    cog.ariaLabel = cog.title;
    cog.dataset.go = 'cog' + board.id;
    const name = el('span', 'tree__name', board.name);
    name.title = [board.name, board.location].filter(Boolean).join(', ');
    tree.append(el('div', 'tree__board ' + colourOf(board), fold, tile(board), name, closed && sum ? el('span', 'count', sum.toLocaleString('en-GB')) : null, cog));
    if (closed) continue;
    const fresh = board.pages.filter(p => !p.read).length;
    const here = S.view?.kind === 'pages' && S.view.id === board.id;
    const bell = special('bell', item(fresh ? ' new' : '', 'b' + board.id, 'Notifications', fresh, here, () => show({ kind: 'pages', id: board.id })));
    tree.append(el('div', 'tree__special ' + colourOf(board), bell, board.areas.filter(isMail).map(a => special('lock', line(a)))), ...branches(board, board.tree, 0));
    const empty = board.areas.filter(a => !a.total && !isMail(a)).length;
    if (empty) {
      const all = button('tree__all', liked.all.includes(board.id) ? 'Hide empty areas' : many(empty, 'empty area'), () => { like({ all: swap(liked.all, board.id) }); drawTree(); });
      all.dataset.go = 'all' + board.id;
      tree.append(all);
    }
  }
  const own = el('div', 'tree__own');
  for (const [state, { name }] of Object.entries(LETTERS)) {
    const n = state === 'sent' ? 0 : S.letters.filter(l => l.state === state).length;
    own.append(item(n ? ' new' : '', state, name, n, S.view?.kind === state, () => showLetters(state), icon(state)));
  }
  const more = button('tree__connect', 'Connect a board', () => connectBoard(), 'So that NoCarrier can get and send its mail itself');
  more.prepend(icon('call'));
  more.dataset.go = 'connect';
  own.append(more);
  tree.append(own);
  tree.scrollTop = at;
});

async function boardMenu(board) {
  const ours = row => S.areas.get(row.area)?.board.id === board.id;       // by its number: a packet that comes meanwhile makes the boards anew
  const total = board.areas.reduce((n, a) => n + a.total, 0);
  const facts = [['Where', board.location], ['SysOp', board.sysop], ['You are', board.member], ['Packet name', board.code], ['Kept here', many(total, 'message')],
    ['Connected', connected(board) && lineOf(board)], ['Last call', connected(board) && (board.called ? long(board.called) : 'Not yet')]];
  const list = el('dl', 'about', ...facts.filter(f => f[1]).flatMap(([k, v]) => [el('dt', '', k), el('dd', '', v)]));
  const does = await question(board.name, [list], [['Close', null], ...(connected(board) ? [['Get and Send', 'call'], ...(byFtp(board) ? [['Change connection', 'change']] : []), ['Disconnect', 'part']] : [['Connect', 'connect']]), ['Mark everything read', 'read'], ['Remove from this computer', 'forget', 'danger']]);
  if (does === 'call') return getAndSend([board]);
  if (does === 'part') return askDisconnect(board);
  if (does === 'connect') return connectBoard();
  if (does === 'change') return connectBoard(board);
  if (does === 'read') {
    for (const a of board.areas) if (a.unread) await keep('mark_area', { id: a.id });
    await refresh();
  }
  if (does !== 'forget') return;
  const waiting = S.letters.filter(l => ours(l) && l.state !== 'sent').length;
  const sure = await question(`Remove ${board.name}?`, [
    `Its ${many(total, 'message')} and everything you wrote to it go from this computer, and cannot be brought back.`,
    ...(waiting ? [`That includes ${many(waiting, 'letter')} you have not sent.`] : []), 'Nothing changes on the board itself.'],
  [['Keep it', null], ['Remove it', true, 'danger']]);
  if (!sure) return;
  await leaveWriting();
  if (connected(board) && !await disconnect(board)) return;
  await call('forget', { id: board.id });
  await refresh();
  say(`${board.name} is off this computer`);
}

// ---- which list ----------------------------------------------------------------------------------------------------

let keeping = Promise.resolve();
/** Has the core keep a change. A list asked for meanwhile waits for it, or it would show how things were. */
function keep(name, args) {
  const does = call(name, args);
  keeping = Promise.allSettled([keeping, does]);
  return does;
}

let showing = 0;
async function show(view) {
  const turn = ++showing;
  await leaveWriting();
  await keeping;
  const rows = await listed(view);
  if (turn !== showing) return;                       // another was asked for since
  S.view = view;
  S.rows = rows;
  S.open = null;
  S.picked = new Set();
  S.anchor = null;
  S.message = null;
  $('rows').scrollTop = 0;
  $('work').classList.remove('over');
  if (view.kind !== 'find') $('find').value = '';
  if (view.kind === 'area') like({ place: view.id });
  drawTree();
  drawList();
  drawMessage();
}

const letterRows = state => S.letters.filter(l => l.state === state).map(l => ({
  id: l.id, letter: l, area: l.area, from: l.to || 'Nobody yet', to: where(l.area), subject: l.subject || 'No subject', written: l.changed, private: l.private, read: true,
}));

const boardOf = id => S.boards.find(b => b.id === id);
const pageRows = board => board.pages.map(p => ({ id: p.id, page: p, from: board.name, to: '', subject: p.title, written: '', read: p.read }));

async function listed(view) {
  if (view.kind === 'area') return call('messages', { id: view.id });
  if (isLetters(view)) return letterRows(view.kind).reverse();
  if (view.kind === 'pages') return pageRows(boardOf(view.id));
  if (view.kind !== 'find') {
    const got = await call('search', { [view.kind]: true });
    view.more = got.more;
    return got.rows.reverse();
  }
  const near = S.areas.get(view.near), found = await call('search', { words: view.words, board: view.scope === 'board' ? near?.board.id : null, area: view.scope === 'area' ? near?.id : null });
  view.more = found.more;
  return found.rows.reverse();
}

const showArea = id => {
  const a = S.areas.get(id), over = a.path.slice(0, -1).map((_, n) => `${a.board.id}\t${a.path.slice(0, n + 1).join('\t')}`);
  if (liked.folded.some(key => over.includes(key))) like({ folded: liked.folded.filter(key => !over.includes(key)) });       // in sight in the tree
  return show({ kind: 'area', id });
};
export const showLetters = state => show({ kind: state });

async function showFirst() {
  const all = [...S.areas.values()], area = S.areas.get(liked.place) || all.find(a => a.unread) || all.find(a => a.total) || all[0];
  if (area) await showArea(area.id);
}

/** Reads the list again where it is, after something in it changed. */
export async function refresh() {
  await reload();
  const view = S.view;
  if (!view) return showFirst();
  const rows = await listed(view);
  if (S.view !== view) return;
  S.rows = rows;
  const open = rows.find(r => r.id === S.open), here = new Set(rows.map(r => r.id)), were = S.picked.size;
  S.picked = new Set(open && [...S.picked].filter(id => here.has(id)));
  if (!open) { S.open = null; S.message = null; $('work').classList.remove('over'); drawMessage(); }
  else if (open.letter && S.picked.size < 2 && inSight()) drawLetter(open.letter);
  drawList();
  if (S.picked.size && S.picked.size < were) await choose([...S.picked], S.open, false);
}

// ---- the list ------------------------------------------------------------------------------------------------------

const rowHeight = () => parseFloat(getComputedStyle($('rows')).getPropertyValue('--row-h')) || 22;
const threaded = () => liked.threads && S.view?.kind === 'area';
/** How a sorted column runs, for those who cannot see its arrow. */
const runs = sort => sort === 'written' ? (liked.dir > 0 ? 'oldest first' : 'newest first') : liked.dir > 0 ? 'A to Z' : 'Z to A';

function drawCount() {
  const view = S.view, pages = view.kind === 'pages', board = pages ? boardOf(view.id) : S.areas.get(view.id)?.board, news = S.rows.filter(r => !r.read).length;
  $('listCount').textContent = S.picked.size > 1 ? `${S.picked.size.toLocaleString('en-GB')} of ${S.rows.length.toLocaleString('en-GB')} chosen`
    : view.more ? `The newest ${S.rows.length}` + (view.kind === 'find' ? ': add a word to find fewer' : '')
    : isLetters(view) ? LETTERS[view.kind].says : [board?.name, many(S.rows.length, pages ? 'notification' : 'message'), news && `${news.toLocaleString('en-GB')} unread`].filter(Boolean).join(', ');
}

function drawList() {
  const view = S.view;
  if (!view) return;
  const found = view.kind === 'find', letters = isLetters(view), pages = view.kind === 'pages';
  if (threaded()) unfoldTo(S.picked);
  S.entries = arrange(S.rows, { threads: threaded(), sort: liked.sort, dir: liked.dir, shut: S.shut });
  $('listName').textContent = GATHERED[view.kind] || (letters ? LETTERS[view.kind].name : pages ? 'Notifications' : S.areas.get(view.id).name);
  drawCount();
  const [from, to] = letters ? ['To', 'Area'] : ['From', view.kind in GATHERED ? 'Area' : 'To'];
  for (const h of $('heads').querySelectorAll('button')) {
    if (h.dataset.sort === 'from') h.textContent = from;
    if (h.dataset.sort === 'to') h.textContent = to;
    const sorted = h.dataset.sort === liked.sort;
    if (sorted) h.dataset.dir = liked.dir > 0 ? 'up' : 'down'; else delete h.dataset.dir;
    h.ariaLabel = sorted ? `${h.textContent}, ${runs(liked.sort)}` : null;
  }
  const acts = [];
  if (view.kind === 'area') {
    if (S.rows.some(r => !r.read)) acts.push(button('quiet', 'Mark all read', markAll));
    acts.push(choices('Order of the list',
      ['Threads', liked.threads, () => { like({ threads: true }); redraw(); }, 'Answers under the message they answer'],
      ['Flat', !liked.threads, () => { like({ threads: false }); redraw(); }, 'One after another']));
  }
  if (found && S.areas.has(view.near)) {
    const near = S.areas.get(view.near), scope = (text, value, title) => [text, view.scope === value, () => show({ ...view, scope: value }), title];
    acts.push(choices('Where to look', scope('Everywhere', 'all', 'Every board'), scope('This board', 'board', near.board.name), scope('This area', 'area', near.name)));
  }
  redrawn($('listActs'), () => $('listActs').replaceChildren(...acts));
  const note = $('listNote'), parts = letters ? letterActs(view.kind) : [];
  note.hidden = !parts.length;
  note.replaceChildren(...parts);
  const h = rowHeight();
  $('rowsAll').style.height = S.entries.length * h + 'px';
  drawRows();
  drawTools();
  toList();
}

const NOTHING = { area: 'Empty', find: 'Nothing found.', mine: 'No mail to you yet.', starred: 'Nothing starred. Press S on a message you want to come back to.', pages: 'Empty', draft: 'No drafts.', outbox: 'Nothing is waiting to go.', sent: 'Nothing has been sent yet.' };

/** Only the rows in sight are made, so an area can hold any number. */
function drawRows() {
  const box = $('rows'), h = rowHeight(), first = Math.max(0, Math.floor(box.scrollTop / h) - 4), last = Math.ceil((box.scrollTop + box.clientHeight) / h) + 4;
  $('rowsAll').replaceChildren(...S.entries.slice(first, last).map((e, n) => row(e, (first + n) * h)));
  if (!S.entries.length) $('rowsAll').append(el('p', 'rows__none', NOTHING[S.view.kind]));
  const open = $('r' + S.open);
  if (open) box.setAttribute('aria-activedescendant', open.id); else box.removeAttribute('aria-activedescendant');
}

function row(entry, top) {
  const r = entry.row, subject = el('span', 'c-subj'), lines = guides(entry);
  if (threaded()) {
    lines.forEach((more, i) => subject.append(el('i', 't ' + (i < lines.length - 1 ? (more ? 't--on' : '') : more ? 't--tee' : 't--end'))));
    if (entry.kids) {
      const f = el('span', 'fold', entry.shut ? null : el('i', 'fold__down'));
      f.dataset.shut = entry.shut;
      f.title = entry.shut ? 'Show the answers (Right)' : 'Fold the answers away (Left)';
      subject.append(f);
    } else subject.append(el('i', 't t--leaf' + (lines.length ? ' t--join' : '')));
  }
  if (r.private) subject.append(icon('lock'));
  if (r.starred) { const star = icon('star'); star.classList.add('starred'); subject.append(star); }
  subject.append(el('span', 'words', r.subject));
  if (entry.shut) subject.append(el('span', 'more', many(entry.hidden, 'answer') + (entry.hiddenUnread ? `, ${entry.hiddenUnread} unread` : '')));
  const to = S.view.kind in GATHERED ? where(r.area) : r.to_member ? el('span', 'you', 'you') : r.to;
  const dot = el('span', 'dot');
  if (!r.letter && !r.page) dot.title = r.read ? 'Mark as unread (U)' : 'Mark as read (U)';
  const line = el('div', 'row' + (r.read ? '' : ' new') + (r.id === S.open ? ' now' : ''), dot, el('span', 'c-from', r.from), el('span', 'c-to', to), subject, el('span', 'c-date', short(r.written, YEAR)));
  line.id = 'r' + r.id;
  line.role = 'treeitem';
  line.ariaLevel = entry.depth + 1;
  line.ariaSelected = S.picked.has(r.id);
  if (entry.kids) line.ariaExpanded = !entry.shut;
  line.style.top = top + 'px';
  tip(line, [r.from, r.subject].filter(Boolean).join(': '));
  const said = r.letter ? `to ${r.from}, ${r.to}` : `from ${r.from}${r.to_member ? ' to you' : r.to && ` to ${r.to}`}`;
  line.ariaLabel = [!r.read && 'unread', r.starred && 'starred', r.private && 'private', r.subject, entry.shut && many(entry.hidden, 'answer') + (entry.hiddenUnread ? `, ${entry.hiddenUnread} unread` : ''), r.page ? '' : said, short(r.written, YEAR)].filter(Boolean).join(', ');
  return line;
}

const entryAt = e => S.entries[Math.floor((e.clientY - $('rows').getBoundingClientRect().top + $('rows').scrollTop) / rowHeight())];
const place = id => S.entries.findIndex(e => e.row.id === id);

function reveal(id) {
  const n = place(id), box = $('rows'), h = rowHeight();
  if (n < 0) return;
  if (n * h < box.scrollTop) box.scrollTop = n * h;
  else if ((n + 1) * h > box.scrollTop + box.clientHeight) box.scrollTop = (n + 1) * h - box.clientHeight;
}

/** Draws the list again after its order or its size changed, with the open message still in sight. */
function redraw() {
  if (!S.view) return;
  drawList();
  if (S.open != null) { reveal(S.open); drawRows(); }
}

function fold(entry, shut) {
  if (!entry?.kids || entry.shut === shut) return;
  const top = entry.row.id, were = S.picked.size;
  if (shut) {                                                          // none stays chosen out of sight
    S.shut.add(top);
    for (const r of withFolded([{ ...entry, shut }], new Set([top]), S.rows)) if (r.id !== top) S.picked.delete(r.id);
  } else S.shut.delete(top);
  drawList();
  if (S.picked.size < were) choose(S.picked.size ? [...S.picked] : [top], top, false);
}

/** Unfolds what these rows are folded away under. Says whether anything was. */
function unfoldTo(ids) {
  if (!S.shut.size) return false;
  const byId = new Map(S.rows.map(r => [r.id, r])), seen = new Set();
  let changed = false;
  for (const id of ids)
    for (let up = byId.get(byId.get(id)?.parent); up && !seen.has(up.id); up = byId.get(up.parent)) { seen.add(up.id); changed = S.shut.delete(up.id) || changed; }
  return changed;
}

async function mark(rows, read) {
  rows = rows.filter(r => r.read !== read && !r.letter && !r.page);
  if (!rows.length) return;
  const boards = S.boards;
  await keep('mark', { ids: rows.map(r => r.id), read });
  if (S.boards !== boards) return refresh();
  for (const r of rows.filter(r => r.read !== read)) {         // a second click may have been quicker
    r.read = read;
    const a = S.areas.get(r.area);
    if (a) a.unread += read ? -1 : 1;
    if (r.to_member) S.counts.mine += read ? -1 : 1;
  }
  drawTree();
  drawList();
}

/** The message the keys and buttons are for: the one chosen in the list, in the message pane or not. */
const chosen = () => S.picked.size > 1 ? null : S.rows.find(r => r.id === S.open && !r.letter && !r.page);
/** All that are chosen, one or more. */
const allChosen = () => S.rows.filter(r => S.picked.has(r.id));

/** Puts a star on what is chosen, or takes it off if they all have one. */
async function star() {
  const all = allChosen().filter(r => !r.letter && !r.page), on = all.some(r => !r.starred);
  if (!all.length) return;
  await keep('star', { ids: all.map(r => r.id), on });
  for (const r of all) r.starred = on;
  if (S.message && all.some(r => r.id === S.message.id)) { S.message.starred = on; $('star').ariaPressed = on; }
  drawList();
}

/** Marks what is chosen read, or unread if it all is. */
async function readOrNot() {
  const all = allChosen();
  await mark(all, all.some(r => !r.read));
  if (S.picked.size > 1) drawMessage();
}

/** Chooses these rows. One is opened; with more, the message pane says how many. `now` is the row the keyboard is on. */
function choose(ids, now, asked = true) {
  if (ids.length === 1) return openRow(ids[0], false, asked);
  S.picked = new Set(ids);
  S.open = S.picked.has(now) ? now : ids.at(-1) ?? null;
  S.message = null;
  if (S.open != null) reveal(S.open);
  drawRows();
  drawCount();
  drawMessage();
}

/** All rows from where the choice began to this one, and with `more` those chosen before too. */
function chooseTo(id, more) {
  if (place(S.anchor) < 0) S.anchor = place(S.open) < 0 ? S.entries[0].row.id : S.open;
  const anchor = S.anchor, [from, to] = [place(anchor), place(id)].sort((a, b) => a - b), run = S.entries.slice(from, to + 1).map(e => e.row.id);
  return choose([...new Set(more ? [...S.picked, ...run] : run)], id);
}

function chooseAlso(id) {
  S.anchor = id;
  return choose(S.picked.has(id) ? [...S.picked].filter(x => x !== id) : [...S.picked, id], id);
}

function chooseAll() { if (S.entries.length) return choose(S.entries.map(e => e.row.id), S.open ?? S.entries[0].row.id); }

/** Deletes what is chosen, once the member says so, and goes to the row after it. One at a time, and not what is just being answered. */
export async function remove() {
  if (isBusy() || !S.picked.size) return;
  S.removing = true;
  try { await removeChosen(); } finally { S.removing = false; toList(); }
}

async function removeChosen() {
  const view = S.view;
  const all = withFolded(S.entries, S.picked, S.rows), n = all.length, one = n === 1, letters = isLetters(view), pages = view.kind === 'pages', what = letters ? 'letter' : pages ? 'notification' : 'message';
  const saved = letters && view.kind !== 'sent' ? all.filter(r => r.letter.saved).length : 0;
  const of = (count, says) => count && `${count === n ? (one ? 'It is' : 'They are all') : `${count.toLocaleString('en-GB')} ${count === 1 ? 'is' : 'are'}`} ${says}.`;
  const facts = letters ? [of(saved, 'in a file of replies you saved'), saved && `If that file went to the board, the board has ${saved === 1 ? 'it' : 'them'}.`].filter(Boolean) : [of(all.filter(r => !S.picked.has(r.id)).length, 'folded away under others you chose'), of(all.filter(r => r.starred).length, 'starred'), of(all.filter(r => !r.read).length, 'unread')].filter(Boolean);
  const means = view.kind === 'sent' ? `Only your own ${one ? 'copy goes' : 'copies go'}. The board keeps what you sent.`
    : saved ? 'What you wrote cannot be brought back here.'
    : letters ? `${one ? 'It has' : 'They have'} not been sent, and cannot be brought back.`
    : pages ? `${one ? 'It goes' : 'They go'} from this computer, and ${one ? 'comes' : 'each comes'} back only when the board changes it.`
    : `${one ? 'It goes' : 'They go'} from this computer, and a later packet does not bring ${one ? 'it' : 'them'} back. Nothing changes on the board.`;
  const sure = await question(one ? `Delete this ${what}?` : `Delete ${many(n, what)}?`, [one && all[0].subject, facts.join(' '), means].filter(Boolean), [['Delete', true, 'danger'], ['Keep', null, '']]);
  if (!sure) return;
  const at = S.entries.findIndex(e => S.picked.has(e.row.id)), done = await call(letters ? 'drop_letters' : pages ? 'delete_pages' : 'delete', { ids: all.map(r => r.id) });
  await refresh();
  say(`Deleted ${many(done, what)}`);
  const next = S.view === view && S.open == null && S.entries[Math.min(Math.max(at, 0), S.entries.length - 1)];
  if (next) await openRow(next.row.id);
}

async function markAll() {
  await keep('mark_area', { id: S.view.id });
  await refresh();
}

// ---- the message ---------------------------------------------------------------------------------------------------

/** Opens a row. With the message pane put away it is only chosen, unless `whole`: then it takes the list's place.
 *  One the member did not ask for stays unread. */
async function openRow(id, whole = false, asked = true) {
  const r = S.rows.find(x => x.id === id);
  if (!r) return;
  S.open = S.anchor = id;
  S.picked = new Set([id]);
  if (unfoldTo([id])) drawList();
  reveal(id);
  drawRows();
  drawCount();
  drawTools();
  if (!whole && !inSight()) { S.message = null; $('msg').replaceChildren(); return; }
  if (!liked.msg) $('work').classList.add('over');
  if (r.letter) { S.message = null; drawLetter(r.letter); return; }
  const message = r.page ? { page: r.page, subject: r.subject, board: boardOf(S.view.id), drawn: await call('page', { id }) } : await call('message', { id });
  if (S.open !== id || S.picked.size > 1) return;
  S.message = message;
  drawMessage();
  if (r.page) { r.read = r.page.read = true; drawTree(); drawList(); return; }
  if (asked) await mark([r], true);
}

function backToList() {
  $('work').classList.remove('over');
  redraw();
  $('rows').focus();
}
export const backButton = () => { const b = button('head__back', 'Back to the list', backToList, 'Esc'); return b; };

/** The name of something that has a page on its board's own web site. */
const onSite = (address, name) => button('address', name, () => ask('open_address', { address }), `Open ${address}`);
export const fact = (label, ...value) => el('div', '', el('dt', '', label), el('dd', '', ...value));

/** Text with the words that were searched for lit up. */
const lit = text => S.view?.kind === 'find' ? hits(text, S.view.words).map((part, n) => n % 2 ? el('mark', '', part) : part) : [text];

/** A line of plain text, with its web addresses as buttons that ask before they open. */
function words(line) {
  return addresses(line).flatMap((part, n) => n % 2 ? button('address', part, () => visit(part), 'Open this address') : lit(part));
}

async function visit(address) {
  let to;
  try { to = new URL(address); } catch (_) { throw 'That is not a web address'; }
  const go = await question('Open this address?', [el('p', '', 'It is at ', el('b', '', to.host), '. It opens in your browser, and whoever runs it can see that you came.'), el('p', 'address__whole', to.href)], [['Open it', true], ['Cancel', null]]);
  if (go) await ask('open_address', { address });
}

/** Lines of a message, and pieces in them, that are drawn. With many more the window would stand still while they are laid out. */
const MOST_LINES = 5000, MOST_PIECES = 20000;

/** The rows as they are drawn, as far as a page can take them, and then how many are left. `made` gives a row's elements. */
function drawn(rows, made) {
  const out = [];
  let n = 0;
  for (let pieces = 0; n < rows.length && n < MOST_LINES && pieces < MOST_PIECES; n++) {
    const row = made(rows[n]);
    pieces += row.reduce((sum, e) => sum + e.childNodes.length, 0);
    out.push(n ? '\n' : null, row);
  }
  if (n < rows.length) out.push(el('p', 'unshown', `${many(rows.length - n, 'more line')} not shown here. A message saved as text has them all.`));
  return out;
}

/** A message's rows as plain text, coloured by who said what. */
export const paint = rows => drawn(rows, line => [el('span', kind(line), words(line))]);

const textOfRow = row => row.map(s => s.t).join('');

/** Its rows as the board's own screen shows them. Whole and half blocks are drawn flat, so none show a seam. Without colour a row
 *  is one piece, so its web addresses are whole and can be opened: a colour may change in the middle of one. */
function screen(rows) {
  const BLOCKS = { '█': ' solid', '▀': ' upper', '▄': ' lower' }, inside = liked.colour ? lit : words;
  return drawn(rows, spans => (liked.colour ? spans : [{ t: textOfRow(spans), f: 7, b: 0 }]).flatMap(s =>
    [...s.t.matchAll(/█+|▀+|▄+|[^█▀▄]+/g)].map(([run]) => el('span', `f${s.f} b${s.b}` + (BLOCKS[run[0]] || ''), inside(run)))));
}

/** How large messages are drawn, in percent. At each of them a letter of the board's own screen is a whole number of dots. */
const ZOOMS = [75, 100, 125, 150, 200];
function zoom(to) {
  like({ zoom: to });
  document.documentElement.style.setProperty('--zoom', to / 100);
  const s = $('zoom');
  if (s) s.value = to;
  makeRoom();
}
/** How large the whole window is drawn, in percent: the lists, the buttons and the messages in it. */
const SIZES = [90, 100, 110, 125, 150, 175];

const zoomBy = step => zoom(ZOOMS[Math.max(0, Math.min(ZOOMS.length - 1, ZOOMS.indexOf(liked.zoom) + step))]);

/** The small bar under a message: how large it is, and what else is for the look of it and not for the answer. */
export function messageBar(...more) {
  const s = el('select');
  s.id = 'zoom';
  s.title = 'Zoom (Ctrl and +, - or 0)';
  s.ariaLabel = 'Zoom';
  s.append(...ZOOMS.map(z => new Option(z + '%', z)));
  s.value = liked.zoom;
  s.onchange = () => { zoom(Number(s.value)); $('page').focus(); };
  return el('footer', 'msgbar', s, ...more);
}

/** Colour on or off, with the message at the place it was. */
function colour() {
  const { scrollTop, scrollLeft } = $('page');
  like({ colour: !liked.colour });
  drawMessage();
  $('page').scrollTo(scrollLeft, scrollTop);
}

/** A button with an icon and a word. */
function withIcon(name, text, act, title, cls = '') { const b = button('tool' + cls, '', act, title); b.append(icon(name), el('span', '', text)); b.ariaLabel = text; return b; }

function drawMessage() { redrawn($('msg'), messagePane); toList(); }

function messagePane() {
  const box = $('msg'), m = S.message;
  box.replaceChildren();
  drawTools();
  if (S.picked.size > 1) {
    const letters = isLetters(S.view), pages = S.view.kind === 'pages', all = allChosen(), marks = !letters && !pages;
    box.append(el('div', 'several', el('h2', '', `${many(S.picked.size, letters ? 'letter' : pages ? 'notification' : 'message')} chosen`), el('p', '', 'Ctrl and a click adds one or takes it away. Shift and a click takes all in between. Esc goes back to one.'),
      el('span', 'head__acts', withIcon('delete', 'Delete', remove, 'Del', ' danger'), marks && withIcon('sent', all.some(r => !r.read) ? 'Mark as read' : 'Mark as unread', readOrNot, 'U'), marks && withIcon('star', 'Star', star, 'S'))));
    return;
  }
  if (!m) { if (S.view) box.append(el('p', 'rows__none', S.rows.length ? 'Pick a message to read it.' : '')); return; }
  const a = S.areas.get(m.area), board = m.board || a.board, { look, rows } = m.drawn, asScreen = look !== 'text';
  const top = el('div', 'head__top', el('h2', '', m.subject));
  if (m.private) top.append(el('span', 'you', 'Private'));
  if (!liked.msg) top.prepend(backButton());
  const act = (name, title, does) => { const b = button('iconbtn', '', does, title); b.append(icon(name)); b.ariaLabel = title; return b; };
  const worded = (id, name, text, does, title) => { const b = withIcon(name, text, does, title); b.id = id; return b; };
  const away = act('delete', 'Delete (Del)', remove);
  if (m.page) top.append(el('span', 'head__acts', away));
  else {
    const mark = act('star', 'Star: to come back to it (S)', star);
    mark.id = 'star';
    mark.ariaPressed = m.starred;
    top.append(el('span', 'head__acts', worded('reply', 'reply', 'Reply', () => answer(false), 'Answer where it was written (R)'),
      m.private || a.posts === 'private' ? '' : worded('replyPriv', 'lock', 'Private reply', () => answer(true), 'Answer only the writer (Shift+R)'), worded('forward', 'forward', 'Forward', forward, 'Send it on to somebody else (F)'), mark, away));
  }
  const head = el('header', 'head', top, m.page ? el('dl', 'facts', fact('From', tile(board), board.name)) : el('dl', 'facts', fact('From', el('strong', '', m.from)), fact('To', m.to_member ? el('span', 'you', 'you') : m.to),
    fact('Date', long(m.written)), fact('Area', tile(a.board), a.web ? el('span', '', onSite(a.web, a.name), `, ${a.board.name}`) : where(m.area)), m.answered ? fact('', 'You answered this') : ''));
  const page = el('div', 'page', asScreen ? el('div', 'letter screen' + (liked.colour ? '' : ' screen--plain'), screen(rows)) : el('div', 'letter', paint(rows.map(textOfRow))));
  page.tabIndex = 0;
  page.id = 'page';
  const inColour = asScreen ? act('colour', liked.colour ? 'Colour is on' : 'Colour is off', colour) : null;
  if (inColour) { inColour.id = 'colour'; inColour.ariaLabel = 'Colour'; inColour.ariaPressed = liked.colour; }
  const online = m.web ? act('web', `Open this message on ${m.web.split('/')[2]}`, () => ask('open_address', { address: m.web })) : null;
  const bar = messageBar(inColour, el('span', 'msgbar__gap'), online, m.page ? null : act('text', 'Save as a text file', () => saveText(m.id)), act('print', 'Print (Ctrl+P)', onPaper));
  if (m.page) { box.append(head, el('div', 'spread spread--alone' + (asScreen ? ' spread--screen' : ''), page), bar); return; }
  const side = el('aside', 'margin');
  side.ariaLabel = 'What it answers, and who answered it';
  box.append(head, el('div', 'spread' + (asScreen ? ' spread--screen' : ''), page, side), bar);
  makeRoom();
  const lit = () => page.querySelector('mark')?.scrollIntoView({ block: 'nearest' });
  lit();
  if (liked.side) drawSide(side, m).then(lit);
}

/** Puts what a message answers under it when the page leaves too little room beside it: a narrow pane, or a large zoom. */
function makeRoom() {
  const page = $('page'), spread = page?.parentNode;
  if (spread) spread.classList.toggle('spread--under', spread.clientWidth - page.firstChild.offsetWidth < 260);
}
new ResizeObserver(makeRoom).observe($('msg'));

/** Opens an answer to the message that is chosen, whether or not its pane is there. */
async function answer(priv) {
  const r = chosen();
  if (r && !isBusy()) await write(call('answer', { id: r.id, private: priv }));
}

async function forward() { const r = chosen(); if (r && !isBusy()) await write(call('forward', { id: r.id })); }

/** Prints what is chosen. With the message pane put away it is opened first, as only what is drawn can be printed. */
async function onPaper() {
  if (isWriting() || S.open == null || S.picked.size > 1) return;
  if (!$('msg').querySelector('.head')) await openRow(S.open, true);
  window.print();
}

async function saveText(id) {
  const file = await ask('save_text', { id });
  if (file) say(`Saved ${file}`);
}

let near = { area: null, rows: [] };
/** Beside the message or under it: what it answers, and what was said to it. */
async function drawSide(side, m) {
  if (S.view.kind === 'area' && S.view.id === m.area) near = { area: m.area, rows: S.rows };
  else if (near.area !== m.area) near = { area: m.area, rows: await call('messages', { id: m.area }) };
  const byId = new Map(near.rows.map(r => [r.id, r])), up = byId.get(byId.get(m.id)?.parent), answers = near.rows.filter(r => r.parent === m.id);
  const part = async (r, most) => {
    const who = button('who', '', async () => { if (place(r.id) < 0 && !S.rows.some(x => x.id === r.id)) await show({ kind: 'area', id: r.area }); await openRow(r.id); }, 'Go to this message');
    who.append(el('b', '', r.from), el('span', 'muted', `, ${short(r.written, YEAR)}`));
    const said = paragraphs(textOf(await call('message', { id: r.id })));
    return [who, ...said.slice(0, most).map(p => el(p.table ? 'pre' : 'p', '', p.text))];
  };
  const parts = [];
  if (up) parts.push(el('section', '', el('h3', '', 'This answers'), await part(up, 5)));
  if (answers.length) {
    const first = await Promise.all(answers.slice(0, 6).map(r => part(r, 2)));
    parts.push(el('section', '', el('h3', '', answers.length > 1 ? `${answers.length} answers` : 'Answered by'), first));
  }
  fill(side, parts.length ? parts : el('p', 'muted', 'No answers yet'));
}

// ---- the tools -----------------------------------------------------------------------------------------------------

export function drawTools() {
  const waits = S.letters.filter(l => l.state === 'outbox'), goes = waits.filter(l => connected(S.areas.get(l.area)?.board)).length, out = waits.length - goes;
  $('new').disabled = isWriting() || !S.boards.length;
  $('next').disabled = isWriting() || !(S.boards.some(unread) || S.rows.some(r => !r.read));
  $('find').disabled = !S.boards.length;
  $('save').disabled = !waits.length;
  $('save').classList.toggle('on', out > 0);
  $('waiting').textContent = out || '';
  $('call').classList.toggle('on', goes > 0 && !onLine());
  $('going').textContent = onLine() ? '' : goes || '';
}

async function nextUnread() {
  const at = place(S.open), after = [...S.entries.slice(at + 1), ...S.entries.slice(0, at + 1)].map(e => e.row).find(r => !r.read) || S.rows.find(r => !r.read);
  if (after) return openRow(after.id);
  const areas = [...S.areas.values()], here = areas.findIndex(a => S.view.kind === 'area' && a.id === S.view.id);
  const area = [...areas.slice(here + 1), ...areas.slice(0, here + 1)].find(a => a.unread);
  if (!area) { say('Everything is read'); return; }
  await showArea(area.id);
  await openRow(S.entries.map(e => e.row).find(r => !r.read)?.id ?? S.rows.find(r => !r.read).id);
}

/** Space reads on: down the message, then to the next unread one. */
function readOn() {
  const page = $('page');
  if (page && page.scrollTop + page.clientHeight < page.scrollHeight - 4) page.scrollBy({ top: page.clientHeight - 40 });
  else if (!$('next').disabled) nextUnread();
}

/** Asks whose a packet is, when its short name is that of a board here and something else about it is not. What was said of the one
 *  before it may have told. Gives what became of it, or null when the member would rather not have it. */
async function askWhose(came) {
  const now = await call('settle', { held: came.unsure.held, whose: null });
  if (!now.unsure) return now;
  await reload();
  const { held, alike, board } = now.unsure;
  const whose = await askSame(board, alike, `${came.file} is from a board called ${board.code} for short, and so is a board you have. The rest is not all the same, and two boards can choose one short name.`);
  if (whose) return call('settle', { held, whose });
  await call('refuse', { id: held });
  return null;
}

/** Whether a board that came is one of those here that are `alike`. Gives what the core takes for whose it is, or null. */
export async function askSame(came, alike, says) {
  const board = { ...came, own: came.name }, those = S.boards.filter(b => alike.includes(b.id));
  const line = (label, key) => el('tr', '', el('th', '', label), el('td', '', those.some(b => same(b[key], board[key])) ? board[key] : el('strong', '', board[key])), those.map(b => el('td', '', b[key])));
  const facts = el('table', 'whose', el('tr', '', el('td'), el('th', '', 'This one'), those.map(() => el('th', '', 'Here already'))), line('Board', 'own'), line('SysOp', 'sysop'), line('You are', 'member'));
  const likely = those.some(b => same(b.own, board.own) && same(b.member, board.member));
  const answers = those.map(b => [those.length > 1 ? `Same as ${b.name}` : 'Same board', { same: b.id }, '']), other = ['Another board', 'another', ''];
  const all = likely ? [...answers, other] : [other, ...answers];
  all[0] = all[0].slice(0, 2);
  return question('Is this the same board?', [says, facts,
    'Same board: its messages go with those you have. Another board: it gets a place of its own. Choose that too if two people read here.'], [...all, ['Cancel', null, 'quiet']]);
}

let asking = Promise.resolve();
async function packetsCame(came) {
  for (const [n, c] of came.entries()) if (c.unsure) came[n] = await (asking = asking.catch(() => {}).then(() => askWhose(c)));      // after any other: its answer may do for this one
  came = came.filter(Boolean);
  if (!came.length) return;
  const good = came.filter(c => c.taken), bad = came.filter(c => c.wrong);
  if (good.length) {
    await reload();
    const last = good.at(-1).taken, news = good.reduce((n, c) => n + c.taken.new, 0), had = good.reduce((n, c) => n + c.taken.had, 0), cleared = good.reduce((n, c) => n + c.taken.cleared, 0);
    say(`${good.length > 1 ? `${good.length} packets` : last.name} opened: ${many(news, 'new message')}${had ? `, ${had.toLocaleString('en-GB')} already here` : ''}${cleared ? `, ${many(cleared, 'older one')} cleared` : ''}`);
    if (!isWriting()) {
      const board = S.boards.find(b => b.id === last.board), area = board.areas.find(a => a.unread) || board.areas.find(a => a.total) || board.areas[0];
      if (area) await showArea(area.id);
      $('rows').focus();
    }
    const damaged = good.filter(c => c.taken.damaged).map(c => c.file);
    const back = good.reduce((n, c) => n + c.taken.back, 0);
    if (back) await question(`${many(back, 'letter')} went back to Drafts`, [`The board no longer takes ${back > 1 ? 'letters like those in the areas they were going to. Open them in Drafts and choose others.' : 'a letter like that in the area it was going to. Open it in Drafts and choose another.'}`]);
    if (damaged.length) await question('Part of a packet was damaged', [`Everything that could be read in ${damaged.join(', ')} is here. The board can make the packet again.`]);
    await askLimits();
  }
  if (bad.length) await question(bad.length > 1 ? 'Some files were not opened' : `${bad[0].file} was not opened`, bad.map(b => bad.length > 1 ? `${b.file}: ${b.wrong}` : b.wrong));
}

export async function openPackets() { await packetsCame(await ask('open_packets')); }

/** What NoCarrier keeps to when the member has not chosen: limits, once they have said yes to what would go. */
const FIRST = { keep: 'limits', most: 500, days: 0 };

/** Asks once about the limits, when something would go: who had NoCarrier before there were any may have much more here. */
export async function askLimits() {
  const { keeping } = await call('start'), over = keeping ? 0 : await call('over', FIRST);
  if (!over) return;
  const keep = await question(`Keep the newest ${FIRST.most} in each area?`, [`${many(over, 'older message')} would go from this computer. Starred and private messages stay, and so does what you wrote. You can change this in Settings.`],
    [['Keep everything', 'all', ''], [`Keep the newest ${FIRST.most}`, 'limits', 'primary']]);
  if (keep) await keepTo({ ...FIRST, keep });
}

async function keepTo(keeping) {
  const went = await call('keep_to', keeping);
  if (!went) return;
  if (isWriting()) await reload(); else await refresh();
  say(`${many(went, 'older message')} cleared`);
}

/** The part of Settings for how much mail is kept. `read` gives what is chosen there. */
function limits(now) {
  const number = (value, label, none) => Object.assign(el('input'), { type: 'number', min: 0, max: 1000000, value: value || '', placeholder: none, ariaLabel: label });
  const keep = el('select'), most = number(now.most, 'Most messages in each area', 'No limit'), days = number(now.days, 'Days', 'No limit');
  keep.append(new Option('With limits', 'limits'), new Option('Last packet only', 'last'), new Option('Everything', 'all'));
  keep.value = now.keep;
  keep.ariaLabel = 'Messages to keep';
  const field = (text, line) => el('label', 'ask__field ask__field--wide', el('span', '', text), line), note = el('p', 'muted');
  const fields = el('div', '', field('Most in each area', most), field('Days to keep them', days));
  keep.onchange = () => {
    fields.hidden = keep.value !== 'limits';
    note.textContent = { limits: 'The oldest go first. Starred and private messages stay.', last: 'The next packet takes the place of what is here from its board. Starred and private messages stay.', all: 'Nothing goes unless you delete it.' }[keep.value];
  };
  keep.onchange();
  const whole = line => Math.min(Math.max(Math.trunc(+line.value) || 0, 0), 1000000);
  return { parts: [keep, fields, note], read: () => ({ keep: keep.value, most: whole(most), days: whole(days) }) };
}

async function settings() {
  const { version, settings: kept, keeping } = await call('start'), was = keeping || { ...FIRST, keep: 'all' }, mail = limits(was);
  const first = el('input');
  first.type = 'checkbox';
  first.checked = kept.call === 'on';
  first.onchange = () => call('set', { key: 'call', value: first.checked ? 'on' : 'off' });
  const own = (key, lines, value, label) => { const t = el('textarea'); t.rows = lines; t.value = value; t.ariaLabel = label; t.oninput = () => call('set', { key, value: t.value }); return t; };
  const all = el('select');
  all.append(...SIZES.map(s => new Option(s + '%', s)));
  all.value = liked.scale;
  all.ariaLabel = 'Size of everything';
  all.onchange = async () => { like({ scale: +all.value }); await ask('size', { percent: liked.scale }); };
  await question('Settings', [
    el('h3', '', 'Size of everything'), all, el('p', 'muted', 'All of the window, letters and buttons. The zoom under a message is for messages alone.'),
    el('h3', '', 'Messages to keep'), ...mail.parts,
    el('h3', '', 'Your signature'), own('signature', 3, kept.signature || '', 'Your signature'),
    el('h3', '', 'Your taglines, one on each line'), own('taglines', 6, kept.taglines ?? TAGLINES.join('\n'), 'Your taglines'),
    el('h3', '', 'Connected boards'), el('label', 'tick', first, el('span', '', 'Get and Send when NoCarrier starts')),
    el('h3', '', 'NoCarrier'), `Version ${version}. Offline mailer from Reframe. F1 shows the keys.`,
    el('p', 'muted', 'Fonts: Jersey 10 by The Soft Type Project and Cascadia Mono by Microsoft (SIL Open Font Licence), and IBM VGA 8x16 from the Ultimate Oldschool PC Font Pack by VileR (CC BY-SA 4.0).'),
  ], [['Close', null]]);
  const chosen = mail.read();
  if (JSON.stringify(chosen) === JSON.stringify({ keep: was.keep, most: was.most, days: was.days })) return;
  const over = await call('over', chosen);
  if (over && !await question(`Clear ${many(over, 'older message')}?`, ['They are over the limits you chose, and go from this computer. Nothing changes on the board.'], [['Clear them', true, 'danger'], ['Leave it as it was', null, '']])) return;
  await keepTo(chosen);
}

const KEYS = [['Space', 'Read on, through everything'], ['N', 'Next unread message'], ['Up, Down', 'Move in the list'], ['Left, Right', 'Fold a thread, unfold it'], ['Enter', 'Into the message'],
  ['R', 'Reply'], ['Shift+R', 'Private reply'], ['F', 'Forward'], ['S', 'Star it, to come back to'], ['U', 'Read or unread'], ['Del', 'Delete'], ['Shift, Ctrl', 'With a click or the arrows, choose several'], ['Ctrl+A', 'Choose all'], ['/', 'Search'], ['F5', 'Get and Send'], ['Ctrl+O', 'Open packets'], ['Ctrl+N', 'New message'],
  ['Ctrl+Enter', 'Save, to the outbox'], ['Esc', 'Keep as draft'], ['Ctrl+S', 'Save replies'], ['Ctrl+P', 'Print'], ['Ctrl and +, -, 0', 'Messages larger, smaller, as they were'], ['Ctrl+B', 'Boards, there or not'], ['F8', 'Message, there or not'], ['F1', 'These keys']];
const keys = () => question('Keys', [el('dl', 'about', ...KEYS.flatMap(([key, does]) => [el('dt', '', el('kbd', '', key)), el('dd', '', does)]))], [['Close', null]]);

async function find() {
  const typed = $('find').value.trim();
  if (!typed) { if (S.view?.kind === 'find') await (S.areas.has(S.view.near) ? showArea(S.view.near) : showFirst()); return; }
  const was = S.view?.kind === 'find' ? S.view : { scope: 'all', near: S.view?.kind === 'area' ? S.view.id : liked.place };
  await show({ kind: 'find', words: typed, scope: was.scope, near: was.near });
}

// ---- buttons and keys ----------------------------------------------------------------------------------------------

$('open').onclick = $('startOpen').onclick = openPackets;
$('new').onclick = () => writeNew();
$('next').onclick = nextUnread;
$('save').onclick = () => saveReplies();
$('settings').onclick = settings;
$('heads').onclick = e => {
  const sort = e.target.dataset.sort;
  if (!sort) return;
  like({ sort, dir: liked.sort === sort ? -liked.dir : sort === 'written' ? -1 : 1 });
  redraw();
};

let typing = 0, finding = Promise.resolve();
const look = () => { clearTimeout(typing); typing = 0; finding = find(); };
$('find').oninput = () => { clearTimeout(typing); typing = setTimeout(look, 200); };
$('find').onkeydown = async e => {
  if (e.key === 'ArrowDown' || e.key === 'Enter') {
    e.preventDefault();
    if (typing) look();
    await finding;
    $('rows').focus();
    if (S.view?.kind === 'find' && S.entries.length && place(S.open) < 0) await openRow(S.entries[0].row.id);
  }
  if (e.key === 'Escape') { $('find').value = ''; look(); $('rows').focus(); }
};

const rows = $('rows');
let drawing = 0;
rows.onscroll = () => { cancelAnimationFrame(drawing); drawing = requestAnimationFrame(drawRows); };
rows.onclick = e => {
  const entry = entryAt(e);
  if (!entry) return;
  if (e.target.closest('.fold')) fold(entry, !entry.shut);
  else if (e.shiftKey) chooseTo(entry.row.id, e.ctrlKey);
  else if (e.ctrlKey) chooseAlso(entry.row.id);
  else if (e.target.closest('.dot')) mark([entry.row], !entry.row.read);
  else openRow(entry.row.id);
};
rows.ondblclick = e => { const entry = entryAt(e); if (entry && !e.target.closest('.fold, .dot') && !liked.msg) openRow(entry.row.id, true); };
rows.onkeydown = e => {
  const at = place(S.open), entry = S.entries[at], page = Math.max(1, Math.floor(rows.clientHeight / rowHeight()) - 1);
  const go = n => { e.preventDefault(); const to = S.entries[Math.max(0, Math.min(S.entries.length - 1, n))]; if (to && e.shiftKey) chooseTo(to.row.id); else if (to && (to !== entry || S.picked.size > 1)) openRow(to.row.id); };
  switch (e.key) {
    case 'ArrowDown': go(at + 1); break;
    case 'ArrowUp': go(at < 0 ? 0 : at - 1); break;
    case 'PageDown': go(at + page); break;
    case 'PageUp': go(at - page); break;
    case 'Home': go(0); break;
    case 'End': go(S.entries.length - 1); break;
    case 'ArrowLeft': if (entry?.kids && !entry.shut) fold(entry, true); else if (entry?.up) go(S.entries.indexOf(entry.up)); break;
    case 'ArrowRight': if (entry?.shut) fold(entry, false); else if (entry?.kids) go(at + 1); break;
    case 'Enter': if (entry) openRow(entry.row.id, true).then(() => $('page')?.focus()); break;
  }
};

$('tree').onkeydown = e => {
  const step = { ArrowDown: 1, ArrowUp: -1 }[e.key], all = [...$('tree').querySelectorAll('.tree__item')], at = all.indexOf(document.activeElement);
  if (!step) return;
  e.preventDefault();
  all[Math.max(0, Math.min(all.length - 1, at + step))]?.focus();
};

const press = id => { if (!$(id).disabled) $(id).click(); };
/** Keys that move in the list from wherever the keyboard is, unless they mean something there. */
const MOVES = ['ArrowDown', 'ArrowUp', 'PageDown', 'PageUp', 'Home', 'End'];
addEventListener('keydown', e => {
  if (!e.key) return;                                                  // a name chosen from a list comes as a key that is none
  const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;        // the same with Caps Lock on
  if (key === 'F5' || (e.ctrlKey && key === 'r')) e.preventDefault();       // a browser would load the page again, and lose what is being written
  if (document.querySelector('dialog[open]') || (e.ctrlKey && key === 'r')) return;
  if (key === 'F5') { if (!onLine() && !isWriting() && S.boards.some(connected)) press('call'); return; }
  if (e.key === 'F1') { e.preventDefault(); keys(); return; }
  if (e.key === 'F8') { e.preventDefault(); toggle('msg', panesMoved); return; }
  if (e.ctrlKey && key === 'a') {                                      // in a letter or a message it is for the words
    if (S.view && !isWriting() && !e.target.closest('input, textarea, #msg')) { e.preventDefault(); chooseAll(); }
    return;
  }
  if (e.ctrlKey && !e.altKey) {
    const act = { o: () => press('open'), n: () => press('new'), f: () => $('find').focus(), ',': () => press('settings'), b: () => toggle('tree', panesMoved), p: onPaper, '+': () => zoomBy(1), '=': () => zoomBy(1), '-': () => zoomBy(-1), 0: () => zoom(100), s: async () => { await posted(); if (isWriting()) await closeLetter(); else press('save'); }, Enter: () => isWriting() && press('post') }[key];
    if (act) { e.preventDefault(); act(); }
    return;
  }
  if (e.key === 'Escape') { if (isWriting()) closeLetter(); else if (S.picked.size > 1) openRow(S.open); else if ($('work').classList.contains('over')) backToList(); return; }
  if (e.altKey || e.metaKey || e.target.closest('input, textarea, select') || isWriting() || !S.view) return;
  const act = { n: () => press('next'), r: () => answer(e.shiftKey), f: forward, s: star, '?': keys, '/': () => $('find').focus(),
    u: readOrNot, Delete: () => { if (!e.repeat && !e.target.closest('#tree, .menu__box')) remove(); } }[key];
  if (act) { e.preventDefault(); act(); }
  else if (key === ' ' && !e.target.closest('button')) { e.preventDefault(); readOn(); }
  else if (MOVES.includes(key) && !e.target.closest('#rows, #tree, #msg, .edge, .menu__box')) { rows.focus(); rows.onkeydown(e); }
});
// a browser's own menu offers to load the page again: it is only for text that can be copied or typed
addEventListener('contextmenu', e => { if (!e.target.closest('input, textarea') && getSelection().isCollapsed) e.preventDefault(); });

/** After a pane was sized, moved, hidden or shown. */
async function panesMoved() {
  if (liked.msg) $('work').classList.remove('over');
  redraw();
  if (liked.msg && S.open != null && S.picked.size < 2 && !isWriting() && !$('msg').querySelector('.head')) await openRow(S.open);
}

// ---- starting ------------------------------------------------------------------------------------------------------

zoom(liked.zoom);
$('site').onclick = () => ask('open_address', { address: 'https://reframe.foo' });
startPanes(panesMoved);
startLetters();
startLine();
new ResizeObserver(() => { if (S.view) redraw(); }).observe($('rows'));
hear('packets', packetsCame);
for (const [event, over] of [['tauri://drag-enter', true], ['tauri://drag-leave', false], ['tauri://drag-drop', false]]) hear(event, () => document.body.classList.toggle('over', over));
say('No packets opened yet');
$('version').textContent = `NoCarrier ${(await call('start')).version}`;
await reload();
try {
  if (S.boards.length) { say(many(S.boards.reduce((n, b) => n + b.areas.reduce((m, a) => m + a.total, 0), 0), 'message') + ' on this computer'); await showFirst(); }
} finally { await packetsCame(await ask('first_packets')); }          // whatever became of the first list
await askLimits();
await firstCall();
