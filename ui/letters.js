// What the member writes: the writing pane, drafts, the outbox, and saving a file of replies.
import { $, ask, button, call, el, fill, icon, many, now, question, redrawn, say } from './base.js';
import { kind, long, paragraphs, quoted, short } from './mail.js';
import { byFtp, connected, offerToSend } from './line.js';
import { S, backButton, drawTools, fact, messageBar, paint, refresh, reload, remove, showLetters, textOf, tile, where } from './app.js';

/** The three places a letter can be, by the core's names for them. */
export const LETTERS = {
  draft: { name: 'Drafts', says: 'Not finished yet' },
  outbox: { name: 'Outbox', says: 'Waiting to go to the board' },
  sent: { name: 'Sent', says: 'The board has these' },
};

/** The taglines NoCarrier comes with. A member's own take their place. */
export const TAGLINES = [
  'NO CARRIER: not a fault, a way of life.',
  'I read this offline. Nobody was waiting for the phone.',
  'Mum picked up the phone in the middle of thi~#{',
  'ATH0, and so to bed.',
  'My other computer is beige as well.',
  'Carrier lost. Tea found.',
  'Press any key to continue. No, not that one.',
  'Ratio? What ratio?',
  'A packet a day keeps the phone bill away.',
  'All lines are busy. Please read a book.',
  'Hand carried to the modem by a real person.',
  'It was working when I hung up.',
];

// ---- the writing pane ----------------------------------------------------------------------------------------------

/** The letter being written, or null. `changed`: something in it is not kept yet. `typed`: something was, since it was opened.
 *  `named`, `placed`: it is a reply, so who it is to and where it goes are settled. */
let letter = null, changed = false, typed = false, posting = null, keeping = Promise.resolve(), later, named = false, placed = false, taglines = [], tagged = '', signature = '';
export const isWriting = () => letter !== null;
let opening = false;
/** A letter is being written, or its pane is on its way, or something is being deleted: nothing else can begin. */
export const isBusy = () => isWriting() || opening || S.removing;
/** Waits for a letter that is on its way to the outbox: a key pressed meanwhile comes after it. */
export const posted = () => posting?.catch(() => {});

const areaOf = id => S.areas.get(id);
/** An area in a list to choose from. */
const choice = a => new Option((a.posts === 'private' ? '\u{1f512}\ufe0e ' : '') + (a.path.join(' / ') || a.name), a.id);
/** Who it is to is settled: a reply goes to the writer, and what all can read goes to all. */
const toIsSet = () => !letter.private || named;

export async function writeNew() {
  const from = S.view.kind === 'area' && areaOf(S.view.id)?.writes ? areaOf(S.view.id) : [...S.areas.values()].find(a => a.writes);
  if (!from) { question('There is nowhere to write', ['None of your boards has an area you can write in.']); return; }
  const mail = from.posts === 'private';
  await write({ id: 0, kind: 'new', area: from.id, answers: null, to: '', subject: '', body: '', private: mail, state: 'draft', changed: '', saved: '' });
}

/** Opens a letter in the writing pane: a new one, an answer, or one kept earlier. `what` may still be on its way from the core. */
export async function write(what) {
  if (isBusy()) return;
  opening = true;
  try { await open(await what); } finally { opening = false; }
}

async function open(what) {
  const answering = what.answers ? await call('message', { id: what.answers }).catch(() => null) : null;
  const { settings } = await call('start');
  signature = (settings.signature || '').trimEnd();
  taglines = (settings.taglines ?? TAGLINES.join('\n')).split('\n').map(t => t.trim()).filter(Boolean);
  $('tagline').hidden = !taglines.length;
  letter = { ...what };
  changed = typed = false;
  const reply = letter.kind === 'reply', there = areaOf(letter.area);
  named = reply && !letter.why && !!(answering ? answering.from : letter.to).trim();          // one that came back may need another name or place
  placed = reply && !letter.why && !!there?.writes && !(there.posts === 'public' && letter.private);       // else the board changed, and the member chooses again
  tagged = '';
  $('work').classList.add('writing');
  $('write').hidden = false;
  $('writeTitle').textContent = { reply: 'Reply', forward: 'Forward' }[letter.kind] || (letter.id ? 'Your letter' : 'New message');
  $('wTo').value = /^all$/i.test(letter.to) ? '' : letter.to;
  $('wSubject').value = letter.subject;
  $('text').value = letter.body + (signature && !letter.id ? '\n\n' + signature : '');
  // only a new message can go to any board: one that is passed on stays on its own
  const boards = S.boards.filter(b => letter.kind === 'new' || b === areaOf(letter.area)?.board).map(b => { const g = el('optgroup'); g.label = b.name; g.append(...b.areas.filter(a => a.writes).map(choice)); return g; });
  $('wArea').replaceChildren(...boards.filter(g => g.children.length));
  drawMargin(answering);
  drawNote();
  drawWho();
  drawNames();
  drawText();
  drawSubject();
  drawSwaps();
  drawTools();
  const first = !toIsSet() && !$('wTo').value ? $('wTo') : !letter.subject ? $('wSubject') : $('text');
  first.focus();
  $('text').selectionStart = $('text').selectionEnd = letter.kind === 'forward' && !letter.id ? 0 : letter.body.length;
  $('text').scrollTop = answering && !letter.id ? $('text').scrollHeight : 0;
}

/** What the member should know of the letter, and what its button does: with a connected board it can go at once. */
function drawNote() {
  const board = areaOf(letter.area)?.board, line = connected(board);
  $('writeNote').textContent = letter.why ? `The board did not take it: ${letter.why}`
    : letter.tried ? 'It was sent, but the line broke before the board answered. If the board has it, a change goes to it as a second message'
    : letter.saved ? 'It is in a file you saved. If the board has that file, a change goes to it as a second message'
    : line ? 'It waits in the outbox until you send it' : 'It waits in the outbox until you save your replies';
  $('writeNote').title = $('writeNote').textContent;
  $('postName').textContent = line ? 'Save/Send' : 'Save';
  $('post').title = line ? 'Put it in the outbox, and send it if you like (Ctrl+Enter)' : 'Put it in the outbox (Ctrl+Enter)';
}

function drawMargin(m) {
  const box = $('writeMargin');
  box.replaceChildren();
  if (!m) return;
  const parts = paragraphs(textOf(m)).map(p => {
    const b = button('bit', '', () => insert(quoted(p.text, m.from, p.table).join('\n') + '\n\n'), 'Quote this');
    b.append(p.table ? el('pre', '', p.text) : p.text);
    return b;
  });
  box.append(el('section', '', el('h3', '', 'You are answering'), el('p', '', el('b', '', m.from), el('span', 'muted', `, ${short(m.written, new Date().getFullYear())}. Click a paragraph to quote it.`)), parts));
}

function insert(text) {
  const t = $('text');
  t.focus();
  t.setRangeText(text, t.selectionStart, t.selectionEnd, 'end');
  touched();
  drawText();
}

/** Offers the names of the board's writers while To is typed. */
async function drawNames() {
  const names = await call('names', { id: areaOf(letter.area).board.id });
  $('names').replaceChildren(...names.map(name => { const o = el('option'); o.value = name; return o; }));
}

/** Says so when nobody of the name in To has written on the board. It only tells: the letter can go. */
async function drawUnknown() {
  const name = $('wTo').value.trim(), board = areaOf(letter.area)?.board, asks = board && !toIsSet() && name && !name.includes('@');
  const unknown = asks && !await call('knows', { board: board.id, name });
  if (!letter || name !== $('wTo').value.trim() || board !== areaOf(letter.area)?.board) return;        // it is another one by now
  $('wUnknown').textContent = unknown && !toIsSet() ? `No messages here from ${name}. Some boards lose mail to an unknown name without saying so.` : '';
}

/** Puts a tagline last in the letter, in the place of the one there. */
function tagline() {
  const t = $('text'), at = t.selectionStart, text = t.value.trimEnd(), from = text.lastIndexOf('\n') + 1;
  const last = text.startsWith('... ', from) ? text.slice(from + 4) : '', had = last && (last === tagged || taglines.includes(last));
  const rest = (had ? text.slice(0, from) : text).trimEnd(), others = taglines.filter(x => !had || x !== last), next = (others.length ? others : taglines)[Math.floor(Math.random() * (others.length || taglines.length))];
  t.value = `${rest}\n\n... ${next}\n`;
  tagged = next;
  t.focus();
  t.selectionStart = t.selectionEnd = Math.min(at, rest.length);
  touched();
  drawText();
}

/** Who can read it follows from the area. Only one that takes both kinds has a tick for it, and a reply is as it was begun. */
function drawWho() {
  const a = areaOf(letter.area), asks = (a?.posts === 'either' && !placed) || (a?.posts === 'public' && letter.private);
  if (a?.posts === 'private') letter.private = true;
  $('wArea').value = letter.area;
  $('wArea').hidden = placed;
  $('wPlace').hidden = !placed;
  fill($('wPlace'), letter.private ? icon('lock') : '', el('span', '', a?.name));
  $('wPlace').title = a ? where(a.id) : '';
  $('wPrivateName').hidden = $('wPrivateTick').hidden = !asks;
  $('wPrivate').checked = letter.private;
  const set = toIsSet();
  $('wTo').hidden = set;
  $('wToName').hidden = !set;
  fill($('wToName'), el('span', '', letter.to || 'All'));
  $('wUnknown').textContent = '';
  drawUnknown();
}

function setPrivate(on) {
  letter.private = on;
  if (!on && letter.kind !== 'reply') letter.to = 'All';
  touched();
  drawWho();
}

function goTo(id) {
  letter.area = id;
  const a = areaOf(id);
  setPrivate(a.posts === 'private' || (letter.private && a.posts === 'either'));
  drawNote();
  drawNames();
  drawSubject();
  drawSwaps();
}

/** Letters of a subject that a board without long names takes. */
const LONGEST = 25;
/** Says how long a subject the board takes, and turns the field red when it is longer: the board would cut it there. */
function drawSubject() {
  const cuts = !areaOf(letter.area)?.board.long_names, over = cuts && $('wSubject').value.trim().length > LONGEST;
  $('wMost').textContent = cuts ? `(Max ${LONGEST} Chr)` : '';
  $('fields').classList.toggle('fields--most', cuts);
  $('wSubject').ariaInvalid = over;
  $('wSubject').title = over ? `The board cuts it after ${LONGEST} characters` : '';
}
/** Lines of a letter that are coloured: it is done again with every key. */
const COLOURED = 2000;
let swaps = new Map(), asked = 0, painted = [], paintedFor = '';
/** The letter as it is typed, with the letters the board has not got marked. The typing itself is on top of it. Only the lines that
 *  are not as they were are made again: a letter can have a long quote in it. */
function drawText() {
  const t = $('text'), marked = swaps.size ? new RegExp(`([${[...swaps.keys()].map(c => c.replace(/[\\\]^-]/g, '\\$&')).join('')}]+)`, 'u') : null;
  const paint = $('paint'), rows = t.value.split('\n'), rest = rows.splice(COLOURED), letters = [...swaps.keys()].join('');
  if (paintedFor !== letters || !paint.lastChild) { fill(paint, el('span')); painted = []; paintedFor = letters; }
  let top = 0, end = 0;
  while (top < Math.min(rows.length, painted.length) && rows[top] === painted[top]) top++;
  while (end < Math.min(rows.length, painted.length) - top && rows.at(-1 - end) === painted.at(-1 - end)) end++;
  for (let n = painted.length - top - end; n > 0; n--) paint.children[top].remove();
  paint.children[top].before(...rows.slice(top, rows.length - end).map(line => el('span', kind(line), marked ? line.split(marked).map((p, n) => n % 2 ? el('span', 'swap', p) : p) : line, '\n')));
  painted = rows;
  const more = rest.map(line => line + '\n').join('');
  if (paint.lastChild.textContent !== more) paint.lastChild.textContent = more;
  paint.scrollTop = t.scrollTop;
  drawCaret();
}

async function drawSwaps() {
  const turn = ++asked, subject = $('wSubject').value.trim(), found = await call('changes', { area: letter.area, text: subject + '\n' + $('text').value });
  if (turn !== asked || !letter) return;
  swaps = new Map(found);
  const line = $('swaps'), by = new Map(), board = areaOf(letter.area)?.board;
  for (const [from, to] of found) if (by.has(to)) by.get(to).push(from); else by.set(to, [from]);
  line.hidden = !found.length;
  line.replaceChildren(found.length ? `${board?.name} has not got every letter you typed, so:` : '');
  for (const [to, from] of [...by].slice(0, 12)) line.append(el('span', '', el('b', '', from.slice(0, 10).join(' ')), from.length > 10 && ` and ${from.length - 10} more`, from.length > 1 ? ' become ' : ' becomes ', el('b', '', to)));
  drawText();
}

function drawCaret() {
  const t = $('text'), before = t.value.slice(0, t.selectionStart).split('\n');
  $('statusEnd').textContent = letter ? `Line ${before.length}, column ${before.at(-1).length + 1}` : '';
}

function touched() {
  changed = typed = true;
  clearTimeout(later);
  later = setTimeout(() => { keep('draft'); drawSwaps(); }, 1200);
}

/** Keeps the letter in the store, one keep after another, so a slow one can never undo a later one. */
function keep(state) {
  clearTimeout(later);
  const mine = letter;
  keeping = keeping.catch(() => {}).then(async () => {
    if (mine !== letter) return;
    Object.assign(mine, { to: toIsSet() ? mine.to || 'All' : $('wTo').value.trim(), subject: $('wSubject').value.trim(), body: $('text').value });
    changed = false;
    try { mine.id = await call('keep', { letter: { ...mine, state }, now: now() }); } catch (e) { changed = true; throw e; }
    mine.state = state;
    if (state === 'draft') $('writeNote').textContent = `Kept as a draft at ${now().slice(11)}`;
  });
  return keeping;
}

function close() {
  clearTimeout(later);
  letter = null;
  changed = false;
  keeping = Promise.resolve();                         // that one could not be kept is no matter for the next
  swaps = new Map();
  $('work').classList.remove('writing');
  $('write').hidden = true;
  drawCaret();
  drawTools();
}

/** Closes the writing pane. What was typed is kept as a draft; an answer nobody typed in is not. */
export async function leaveWriting() {
  await posted();
  if (!letter) return;
  do await (changed ? keep('draft') : keeping); while (letter && changed);       // more may be typed while it is kept
  if (!letter) return;
  close();
  await reload();
}

/** Puts the letter away: with `asDraft` in Drafts, else where it was if nothing in it was changed. */
export async function closeLetter(asDraft = false) {
  await posted();
  const l = letter;
  if (!l) return;
  if (asDraft && l.state === 'outbox') await keep('draft');
  await leaveWriting();
  await backFrom();
  if (l.id) say(l.state === 'outbox' ? 'Still in the Outbox' : 'Kept in Drafts');
}

async function backFrom() {
  await refresh();
  $('rows').focus();
}

async function discard() {
  await posted();
  if (!letter) return;
  const sure = !letter.id && !typed ? true : await question('Throw this letter away?', ['It cannot be brought back.'], [['Keep writing', null], ['Throw it away', true, 'danger']]);
  if (!sure) return;
  clearTimeout(later);
  await keeping.catch(() => {});
  if (letter.id) await call('drop_letters', { ids: [letter.id] });
  close();
  await backFrom();
}

/** Puts the letter in the outbox. Gives its board when that is connected. */
async function post() {
  if (signature && $('text').value.trim() === signature.trim()) throw 'There is nothing in it yet';
  const mine = letter;
  do await keep('outbox'); while (letter === mine && changed);
  if (letter !== mine) return;                        // it was put away first
  const { board } = areaOf(letter.area), line = connected(board);
  close();
  await backFrom();
  say(`In the outbox for ${board.name}. ${line ? 'Get and Send takes it to the board.' : 'Save your replies when you have finished writing.'}`);
  return line ? board.id : null;
}

// ---- drafts, outbox and sent ---------------------------------------------------------------------------------------

/** A letter that is kept, in the message pane. */
export function drawLetter(l) {
  const a = areaOf(l.area), acts = el('span', 'head__acts');
  if (l.state !== 'sent') acts.append(button('primary', l.state === 'draft' ? 'Carry on writing' : 'Change it', () => write(S.letters.find(x => x.id === l.id))));
  else acts.append(button('', 'Send it again', () => unsend(l), 'Puts it back in the outbox, if the board did not take it'));
  acts.append(button('danger', 'Delete', remove, 'Del'));
  const top = el('div', 'head__top', el('h2', '', l.subject || 'No subject'), l.private ? el('span', 'you', 'Private') : null, acts);
  if ($('work').classList.contains('over')) top.prepend(backButton());
  const head = el('header', 'head', top, el('dl', 'facts', fact('To', el('strong', '', l.to || 'Nobody yet')), fact('Written', long(l.changed)), fact('Area', tile(a.board), where(l.area)),
    l.saved ? fact('Saved', long(l.saved)) : '', l.tried ? fact('Sent', `${long(l.tried)}, but the line broke before the board answered. ${byFtp(a.board) ? 'Get and Send asks you before it sends it again' : 'Get and Send tries again, and the board keeps only one'}`) : ''),
    l.why ? el('p', 'head__why', l.state === 'draft' ? `The board did not take it: ${l.why}` : l.why) : '');
  const page = el('div', 'page', el('div', 'letter', paint(l.body.split('\n'))));
  page.tabIndex = 0;
  page.id = 'page';
  redrawn($('msg'), () => $('msg').replaceChildren(head, el('div', 'spread spread--alone', page), messageBar()));
}

async function unsend(l) {
  await call('unsent', { ids: [l.id] });
  await refresh();
  say('Back in the outbox');
}

export const waitingFor = board => S.letters.filter(l => l.state === 'outbox' && areaOf(l.area)?.board.id === board.id);
const boardsWaiting = () => S.boards.filter(b => waitingFor(b).length);

/** What stands over the outbox: for each board whose replies were saved, whether they were sent. */
export function letterActs(state) {
  if (state !== 'outbox') return [];
  return boardsWaiting().flatMap(board => {
    const saved = waitingFor(board).filter(l => l.saved);
    if (!saved.length) return [];
    return [el('div', 'note__one', tile(board), el('span', '', `${many(saved.length, 'reply', 'replies')} saved in ${board.code}.REP. Has ${board.name} got the file?`),
      button('', 'Yes, it is sent', () => markSent(saved)), button('quiet', 'Show the file', () => ask('show_replies', { board: board.id })))];
  });
}

async function markSent(letters) {
  const sent = await call('sent', { ids: letters.map(l => l.id) });
  await refresh();
  say(`${many(sent, 'reply', 'replies')} moved to Sent`);
}

/** It went by FTP and the line broke. Another board might post it twice, where Reframe knows it again. */
const unsure = l => !!l.tried && byFtp(areaOf(l.area).board);
/** The board may have this letter already, and only the member can tell. */
export const asksFirst = l => !!l.saved || unsure(l);

/** Asks about letters the board may have already: in a file that was saved before, or on their way when the line broke. `again` is what
 *  would become of them now. False when the member would rather do nothing. */
export async function settleSaved(board, again) {
  const lost = waitingFor(board).filter(unsure), saved = waitingFor(board).filter(l => l.saved && !unsure(l));
  for (const [letters, title, why] of [
    [lost, `Does ${board.name} have your replies?`, () => `The line broke on ${long(lost[0].tried)} with ${many(lost.length, 'reply', 'replies')} on the way, and the board did not say whether it has them. You can look there first. If you send them again and it has them, they may be there twice.`],
    [saved, `Did ${board.name} get the last file?`, () => `${many(saved.length, 'reply is', 'replies are')} in a file you saved on ${long(saved[0].saved)}.`]]) {
    if (!letters.length) continue;
    const answer = await question(title, [why()], [[`No, ${again}`, 'again'], ['Yes, leave them out', 'sent', ''], ['Cancel', null, 'quiet']]);
    if (!answer) return false;
    if (answer === 'sent') await markSent(letters);
  }
  return true;
}

/** Saves a board's outbox as its file of replies, and says what to do with it. */
export async function saveReplies() {
  if (isWriting()) { await leaveWriting(); await refresh(); }
  const boards = boardsWaiting();
  if (!boards.length) { await refresh(); say('Nothing is in the outbox'); return; }
  const board = boards.length === 1 ? boards[0]
    : await question('Which board?', ['Each board has its own file of replies.'], [...boards.map(b => [`${b.name} (${waitingFor(b).length})`, b, '']), ['Cancel', null, 'quiet']]);
  if (!board) return;
  if (!await settleSaved(board, 'put them in this one too') || !waitingFor(board).length) return;
  const twin = S.boards.find(b => b.id !== board.id && b.code === board.code);
  if (twin && !await question('Two boards want a file with this name', [`${twin.name} takes its replies in ${board.code}.REP as well. Save this one, for ${board.name}, in a folder of its own, so that neither gets the other's.`], [['Go on', true], ['Cancel', null, 'quiet']])) return;
  const saved = await ask('save_replies', { board: board.id, now: now() });
  if (!saved) return;
  await reload();
  await showLetters('outbox');
  say(`Saved ${saved.file}`);
  const next = await question('Your replies are saved', [
    el('p', '', `${many(saved.letters.length, 'reply', 'replies')} for ${board.name} in `, el('b', '', saved.file), ', in ', el('b', '', saved.folder), '.'),
    `Now call ${board.name} and upload that file where you download your packets. It is called “upload replies” or “.REP” on most boards.`,
    'Then come back to the outbox and say it was sent. Until you do, NoCarrier keeps them.'],
  [['OK', null], ['Show the file', 'show']]);
  if (next === 'show') await ask('show_replies', { board: board.id });
}

// ---- starting ------------------------------------------------------------------------------------------------------

export function startLetters() {
  $('text').oninput = () => { touched(); drawText(); };
  $('text').onscroll = () => { $('paint').scrollTop = $('text').scrollTop; };
  $('text').onkeyup = $('text').onclick = drawCaret;
  $('wTo').oninput = () => { touched(); $('wUnknown').textContent = ''; };
  $('wTo').onchange = drawUnknown;
  $('wSubject').oninput = () => { touched(); drawSubject(); };
  $('wArea').onchange = () => goTo(+$('wArea').value);
  $('wPrivate').onchange = () => setPrivate($('wPrivate').checked);
  $('fields').onsubmit = e => e.preventDefault();
  $('tagline').onclick = tagline;
  $('discard').onclick = discard;
  $('draft').onclick = () => closeLetter(true);
  $('post').onclick = async () => {
    if (posting) return;
    const board = await (posting = post().finally(() => { posting = null; }));
    if (board) await offerToSend(board);
  };
  // closing the window with a letter open keeps it first
  window.__TAURI__.window?.getCurrentWindow().onCloseRequested(async e => {
    try { await leaveWriting(); } catch (why) {
      if (!await question('Close without keeping this letter?', [String(why)], [['Go back to it', null], ['Close', true, 'danger']])) e.preventDefault();
    }
  });
}
