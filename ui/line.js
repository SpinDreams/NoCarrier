// Calling a board: connecting to it, Get and Send, and hanging up. What is said to the board is in core/src/line.rs and ftp.rs.
import { $, ask, button, call, el, hear, many, now, question, say } from './base.js';
import { S, askLimits, askSame, drawTools, openPackets, refresh, reload, showLetters } from './app.js';
import { asksFirst, isWriting, leaveWriting, settleSaved, waitingFor } from './letters.js';

let busy = false, hungUp = false;
/** NoCarrier is on the line to a board. */
export const onLine = () => busy;
export const connected = board => !!board?.address;
/** Its line goes by FTP, and not over the web as Reframe's does. */
export const byFtp = board => /^ftps?:/.test(board?.address);
const isPlain = board => /^(http|ftp):/.test(board.address);
/** Where a board is connected, for its cog. */
export const lineOf = board => `${new URL(board.address).host}${byFtp(board) ? ', by FTP' : ''}${isPlain(board) ? ', not protected' : ''}${board.active ? ', active' : ''}`;

/** What went wrong as a sentence: the board's own words may end in a full stop, and ours do not. */
const sentence = text => /[.!?]$/.test(text) ? text : text + '.';

function drawCarrier() {
  $('carrierName').textContent = busy ? 'Online (Carrier Detected)' : 'Offline (No Carrier)';
  $('carrier').classList.toggle('on', busy);
  $('callName').textContent = busy ? 'Hang up' : 'Get and Send';
  $('call').title = busy ? 'Stop the call. What came is kept, and what has not gone stays in the outbox' : 'Send what is in the outbox and get new mail (F5)';
  $('callIcon').setAttribute('href', busy ? '#i-close' : '#i-call');
  $('call').classList.toggle('hangup', busy);
  drawTools();
}

/** Does something on the line. Gives nothing if the line is taken. */
async function calling(work) {
  if (busy) { say('NoCarrier is on the line already'); return; }
  busy = true;
  hungUp = false;
  drawCarrier();
  try { return await work(); } finally { busy = false; drawCarrier(); }
}

const hangUp = () => { hungUp = true; return ask('hang_up'); };

/** What came of a call, for the bottom line: "3 replies sent, 1 came back, 41 new messages". Letters that were sent come back as read ones, and
 *  are not told twice. */
function summary(c) {
  const read = Math.max(0, c.seen - c.sent);
  const parts = [c.sent && `${many(c.sent, 'reply', 'replies')} sent`, c.waits && `${c.waits.toLocaleString('en-GB')} of them to be approved there`, c.refused && `${c.refused.toLocaleString('en-GB')} came back`,
    (c.new || !c.wrong) && (c.new ? many(c.new, 'new message') : 'nothing new'), read && `${read.toLocaleString('en-GB')} already read`,
    c.cleared && `${many(c.cleared, 'older one')} cleared`, c.left && !c.wrong && `${c.left.toLocaleString('en-GB')} more to get`];
  return parts.filter(Boolean).join(', ');
}

/** Calls these boards one after another: what waits goes, and what is new comes. `quiet` tells it in the bottom line only. */
export async function getAndSend(boards, quiet = false) {
  if (busy) { say('NoCarrier is on the line already'); return; }
  if (isWriting()) { await leaveWriting(); await refresh(); }
  const go = [];
  for (const board of boards) {
    if (quiet && waitingFor(board).some(asksFirst)) continue;                 // it would have to ask
    if (await settleSaved(board, 'send them now')) go.push(board.id);
  }
  if (!go.length) return;
  const came = await calling(async () => {
    const all = [];
    for (const id of go) if (!hungUp) all.push(await ask('call_board', { board: id, now: now() }));
    return all;
  });
  if (!came) return;
  if (isWriting()) await reload(); else await refresh();                          // one may have been begun meanwhile
  say(came.map(c => `${c.name}: ${[summary(c), c.wrong && (hungUp ? 'you hung up' : 'the call ended early')].filter(Boolean).join(', ')}`).join('. '));
  if (quiet) return;
  await askLimits();
  for (const c of came.filter(c => c.wrong && !hungUp)) {
    const again = await question(`The call to ${c.name} ended early`, [sentence(c.wrong), ...(summary(c) ? [`Before that: ${summary(c)}.`] : []), 'Nothing is lost. What has not gone is still in the Outbox.'], [['OK', null], ...(c.unknown ? [['Connect again', true]] : [])]);
    if (again) return connectBoard();
  }
  const back = came.reduce((n, c) => n + c.refused, 0);
  if (back && await question(`${many(back, 'letter')} came back`, [`The board did not take ${back > 1 ? 'them. They are in Drafts, each with the reason' : 'it. It is in Drafts, with the reason'} over it.`], [['Show Drafts', true], ['Close', null]])) await showLetters('draft');
}

/** The button at the top. */
export async function press() {
  if (busy) return hangUp();
  const boards = S.boards.filter(connected);
  return boards.length ? getAndSend(boards) : connectBoard();
}

/** After a letter for a connected board is put in the outbox: whether to send it at once. */
export async function offerToSend(id) {
  const board = S.boards.find(b => b.id === id), others = waitingFor(board).length - 1;
  if (busy) return;
  const go = await question(`Connect to ${board.name} and send it now?`, [others > 0 ? `${many(others, 'other letter')} waiting for that board ${others > 1 ? 'go' : 'goes'} too, and new mail comes.` : 'New mail comes at the same time.'], [['Send now', true], ['Keep in the Outbox', null]]);
  if (go) await getAndSend([board]);
}

const TABS = [['reframe', 'Reframe'], ['ftp', 'FTP'], ['hand', 'By hand']];
/** What the first button says in each. */
const GOES = { reframe: 'Connect', ftp: 'Connect', hand: 'Open packet' };

/** A line to type in, for the question on the screen: Enter there is its first button. */
function typed(cls, value, more) {
  const line = Object.assign(el('input', cls), { value, spellcheck: false, autocomplete: 'off', ...more });
  line.onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); line.closest('dialog').querySelector('.ask__acts button').click(); } };
  return line;
}

/** A list to choose from: `options` are [value, words]. */
function chosen(value, options, change) {
  const list = el('select');
  list.append(...options.map(([is, words]) => new Option(words, is)));
  list.value = value;
  list.onchange = change || null;
  return list;
}

/** What the FTP tab has of a board that is connected so. */
function ftpOf(board) {
  const { hostname, port } = new URL(board.address);
  return { tab: 'ftp', host: hostname, port: port || (board.implicit ? '21' : ''), name: board.login, care: isPlain(board) ? 'ftp' : board.implicit ? 'implicit' : 'ftps', active: board.active };
}

/** Asks for a board, a tab for each way there is, until what was typed leads to one or the member gives up. `find` has what each tab
 *  does with it, and `known` is what is filled in at first. Gives what that found, with its tab as `by`. */
async function askBoard(find, known) {
  const was = { tab: 'reframe', text: '', host: '', port: '', name: '', password: '', care: 'ftps', active: false, wrong: '', ...known };
  for (;;) {
    const text = typed('ask__line', was.text, { placeholder: 'https://bbs.example/mailer#ABCD2345', ariaLabel: 'The line from your board' });
    const host = typed('', was.host, { placeholder: 'bbs.example' }), name = typed('', was.name), password = typed('', was.password, { type: 'password' });
    const field = (label, line) => el('label', 'ask__field', el('span', '', label), line);
    const port = typed('', was.port, { inputMode: 'numeric', maxLength: 5 });
    const open = el('p', 'ask__wrong', 'This method is insecure.');
    const usual = () => { port.placeholder = care.value === 'implicit' ? '990' : '21'; open.hidden = care.value !== 'ftp'; };
    const care = chosen(was.care, [['ftps', 'FTPS'], ['implicit', 'FTPS (implicit)'], ['ftp', 'FTP']], usual);
    const mode = chosen(was.active ? 'active' : 'passive', [['passive', 'Passive'], ['active', 'Active']]);
    usual();
    const panels = {
      reframe: [el('p', '', 'Paste the line from your board’s Offline mail page:'), text],
      ftp: [el('div', 'ask__pair', field('Address', host), field('Port', port)), field('Your name', name), field('Password', password), field('Protection', care), field('Mode', mode), open],
      hand: [el('p', '', 'Open a QWK packet you have downloaded.')],
    };
    for (const [id] of TABS) panels[id] = Object.assign(el('div', 'ask__panel', ...panels[id]), { id: `way-${id}`, role: 'tabpanel' });
    if (was.wrong) panels[was.tab].append(el('p', 'ask__wrong', sentence(was.wrong)));
    const bar = Object.assign(el('div', 'seg'), { role: 'tablist', ariaLabel: 'How the board is reached' });
    const show = (id, keyboard) => {
      was.tab = id;
      for (const tab of bar.children) {
        const on = tab.dataset.way === id;
        tab.classList.toggle('on', on);
        tab.ariaSelected = on;
        tab.tabIndex = on ? 0 : -1;
        panels[tab.dataset.way].hidden = !on;
        if (on && keyboard) tab.focus();
      }
      const go = bar.closest('dialog')?.querySelector('.ask__acts button');
      if (go) go.textContent = GOES[id];
    };
    for (const [id, label] of TABS) {
      const tab = Object.assign(button('', label, () => { show(id); panels[id].querySelector('input')?.focus(); }), { role: 'tab' });
      tab.dataset.way = id;
      tab.setAttribute('aria-controls', `way-${id}`);
      bar.append(tab);
    }
    bar.onkeydown = e => {
      const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key], ids = TABS.map(([id]) => id);
      if (step) { e.preventDefault(); show(ids[(ids.indexOf(was.tab) + step + ids.length) % ids.length], true); }
    };
    show(was.tab);
    const first = was.tab === 'ftp' ? [host, name, password].find(line => !line.value) || password : text;
    first.autofocus = true;
    const go = await question('Connect a board', [bar, ...Object.values(panels)], [[GOES[was.tab], true], ['Cancel', null, 'quiet']]);
    if (!go) return null;
    Object.assign(was, { text: text.value, host: host.value, port: port.value, name: name.value, password: password.value, care: care.value, active: mode.value === 'active', wrong: '' });
    if (was.tab === 'ftp' && /^\s*https?:/.test(was.host)) {
      Object.assign(was, { tab: 'reframe', text: was.host, host: '', wrong: 'That is the line from a board that runs Reframe, so it goes here' });
      continue;
    }
    try {
      const found = await find[was.tab](was);
      return found ? { ...found, by: was.tab } : null;
    } catch (e) {
      if (typeof e !== 'string') throw e;
      if (hungUp) return null;
      was.wrong = e;
    }
  }
}

const findReframe = ({ text }) => calling(() => ask('ask_who', { text }));

/** Tries a board by FTP, and asks what must be asked before the password goes there. */
async function findFtp({ host, port, name, password, care, active }) {
  const given = { host, port, name, password, care, active };
  let met = await calling(() => ask('ask_ftp', { typed: given, yes: '' }));
  while (met?.ask === 'plain' || met?.ask === 'cert') {
    const yes = met.ask, sure = yes === 'plain'
      ? await question(`No protection at ${met.host}`, [met.why ? sentence(met.why) : 'This board has no FTPS.', el('p', 'ask__wrong', 'This method is insecure.')], [['Go on without', true], ['Cancel', null, 'quiet']])
      : await question(`Is this really ${met.host}?`, ['Nobody vouches for its certificate. Many boards make their own. If you go on, NoCarrier remembers this one and accepts no other.'], [['Go on', true], ['Cancel', null, 'quiet']]);
    if (!sure) return null;
    met = await calling(() => ask('ask_ftp', { typed: given, yes }));
  }
  for (let wrong = ''; met?.ask === 'code';) {
    const code = typed('ask__line', '', { placeholder: 'OLDMILL.QWK', ariaLabel: 'The name of its packets', autofocus: true });
    const go = await question('What are its packets called?', ['The board does not say. It is the file you get when you download one.', code,
      wrong && el('p', 'ask__wrong', sentence(wrong))].filter(Boolean), [['Go on', true], ['Cancel', null, 'quiet']]);
    if (!go) return null;
    try { met = await ask('name_ftp', { code: code.value }); } catch (e) {
      if (typeof e !== 'string') throw e;
      wrong = e;
    }
  }
  return met;
}

/** What the board's own page says, before it is connected. Gives whose it is: `whose` is null for a new board. */
async function sureOfReframe({ who, host, plain, alike, board, computer }) {
  const sure = await question(`Connect to ${who.name}?`, [
    el('dl', 'about', ...[['Board', who.name], ['At', host], ['You are', who.member]].flatMap(([k, v]) => [el('dt', '', k), el('dd', '', v)])),
    `The board gives this computer a key for offline mail and nothing else. It is called ${computer} there, and you can take the key away on the board’s web site.`,
    'A board takes one program for each member. If another one is connected, on this computer or elsewhere, this takes its place.',
    who.mark && 'Mail you get here is marked read on the board too. The board’s Offline mail page has a tick for that.',
    plain && el('p', 'ask__wrong', 'This address is not protected (http). Anybody on the same network could read your mail and take the key. Go on only if the network is your own.'),
  ].filter(Boolean), [['Connect', true], ['Cancel', null, 'quiet']]);
  if (!sure || !alike.length) return sure && { whose: null };
  const whose = await askSame(board, alike, `${who.name} is called ${board.code} for short, and so is a board you have. The rest is not all the same, and two boards can choose one short name.`);
  return whose && { whose };
}

/** An FTP server says nothing of its board but the name of its packets, so there is little to compare. */
async function sureOfFtp({ host, alike, board }) {
  if (!alike.length) return { whose: null };
  const those = S.boards.filter(b => alike.includes(b.id));
  const whose = await question('Is it a board you have?', [`The packets at ${host} are called ${board.code}, and so are those of ${those.map(b => b.name).join(' and ')}, which you have here. Two boards can choose one short name.`],
    [...those.map((b, n) => [`It is ${b.name}`, { same: b.id }, n ? '' : undefined]), ['Another board', 'another', ''], ['Cancel', null, 'quiet']]);
  return whose && { whose };
}

/** Connects a board. `change` is one by FTP that is to be reached in another way, or with a new password. */
export async function connectBoard(change) {
  if (busy) { say('NoCarrier is on the line already'); return; }
  const found = await askBoard({ reframe: findReframe, ftp: findFtp, hand: () => ({}) }, change && ftpOf(change));
  if (!found) return;
  if (found.by === 'hand') return openPackets();
  const ftp = found.by === 'ftp', same = ftp && found.alike.includes(change?.id);
  const sure = same ? { whose: { same: change.id } } : await (ftp ? sureOfFtp : sureOfReframe)(found);
  if (!sure) return;
  const done = await calling(() => ask(ftp ? 'connect_ftp' : 'connect', sure));
  if (!done) return;
  await refresh();
  const { name } = S.boards.find(b => b.id === done.board), what = ftp ? 'password' : 'key';
  say(`Connected to ${name}`);
  if (!done.kept) await question(`The ${what} is not kept`, [`This computer has no store of passwords that NoCarrier can use, so it forgets the ${what} when it closes. You can connect again then.`]);
  if (await question(`${name} is connected`, ['Get and Send, at the top, sends what is in the Outbox and gets your new mail.'], [['Get and Send', true], ['Later', null]])) await getAndSend([S.boards.find(b => b.id === done.board)]);
}

/** Disconnects a board at both ends. Says whether it is. */
export async function disconnect(board) {
  const told = await calling(() => ask('disconnect', { board: board.id }));
  if (told === undefined) return false;
  if (!told) await question('The board was not told', [`This computer has forgotten its key. ${board.name} could not be reached, so take NoCarrier off its list of connected programs yourself.`]);
  return true;
}

export async function askDisconnect(board) {
  if (!await question(`Disconnect ${board.name}?`, ['Its mail stays here, and so does what you wrote. You can go on with packets by hand, or connect again.'], [['Disconnect', true], ['Cancel', null, 'quiet']])) return;
  if (!await disconnect(board)) return;
  await refresh();
  say(`${board.name} is disconnected`);
}

export async function startLine() {
  $('call').onclick = press;
  $('startConnect').onclick = () => connectBoard();
  hear('line', say);
  drawCarrier();
}

/** At start-up, if the member ticked that. Never without protection: on another network a stranger could be at that address. */
export async function firstCall() {
  const { settings } = await call('start'), boards = S.boards.filter(b => connected(b) && !isPlain(b));
  if (settings.call === 'on' && boards.length) await getAndSend(boards, true);
}
