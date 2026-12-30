// The parts of the window that need no window: putting a list in order, and telling a message's lines apart.
// Tested by tests/mail.test.js.

/** Levels of a thread that are drawn. Deeper ones stay at the last step in, so a long argument never leaves the window. */
export const DEEPEST = 12;

const plainSubject = s => s.replace(/^(re:\s*)+/i, '');
const KEYS = {
  written: r => r.written,
  subject: r => plainSubject(r.subject).toLowerCase(),
  from: r => r.from.toLowerCase(),
  to: r => r.to.toLowerCase(),
};

/**
 * The rows of a list in the order they are shown. `rows` come oldest first. Each entry has the row, its depth, the entry it
 * hangs under, whether it is the last there, how many answers it has, and what is folded away under it.
 */
export function arrange(rows, { threads, sort, dir, shut = new Set() }) {
  const key = KEYS[sort], compare = (a, b) => (a < b ? -1 : a > b ? 1 : 0) * dir;
  const entry = row => ({ row, depth: 0, up: null, last: true, kids: 0, shut: false, hidden: 0, hiddenUnread: 0 });
  if (!threads) return rows.map(row => [key(row), entry(row)]).sort((a, b) => compare(a[0], b[0])).map(p => p[1]);

  const under = new Map(rows.map(r => [r.id, []])), tops = [];
  for (const r of rows) (under.get(r.parent) || tops).push(r);
  // every thread from the top down, without calling itself: one thread can be thousands of answers deep
  const walk = top => { const order = [], todo = [top]; while (todo.length) { const r = todo.pop(), kids = under.get(r.id); order.push(r); for (let n = kids.length - 1; n >= 0; n--) todo.push(kids[n]); } return order; };
  const threadsFound = tops.map(top => {
    const order = walk(top);
    return { order, key: sort === 'written' ? order.reduce((newest, r) => r.written > newest ? r.written : newest, '') : key(top) };
  }).sort((a, b) => compare(a.key, b.key));

  const out = [];
  for (const { order } of threadsFound) {
    const made = new Map(), foldedUnder = new Map();
    for (const r of order) {
      const folded = foldedUnder.get(r.parent);
      if (folded) { folded.hidden++; if (!r.read) folded.hiddenUnread++; foldedUnder.set(r.id, folded); continue; }
      const e = entry(r), up = made.get(r.parent), kids = under.get(r.id);
      if (up) { e.up = up; e.depth = up.depth + 1; e.last = under.get(r.parent).at(-1) === r; }
      e.kids = kids.length;
      e.shut = kids.length > 0 && shut.has(r.id);
      if (e.shut) foldedUnder.set(r.id, e);
      made.set(r.id, e);
      out.push(e);
    }
  }
  return out;
}

/** These rows, and every answer folded away under one of them. `entries` is the list as `arrange` gave it, with all of them in it. */
export function withFolded(entries, picked, rows) {
  const all = new Set(entries.filter(e => picked.has(e.row.id)).map(e => e.row.id)), todo = entries.filter(e => e.shut && all.has(e.row.id)).map(e => e.row.id);
  if (todo.length) {
    const under = new Map(rows.map(r => [r.id, []]));
    for (const r of rows) under.get(r.parent)?.push(r.id);
    while (todo.length) for (const id of under.get(todo.pop())) { all.add(id); todo.push(id); }
  }
  return rows.filter(r => all.has(r.id));
}

/** For the thread lines before a row: for each level, whether more answers follow at that level. */
export function guides(entry) {
  const out = [];
  for (let e = entry; e.up && out.length < DEEPEST; e = e.up) out.unshift(!e.last);
  return out;
}

/** What a line is: 'q1' quotes, 'q2' quotes a quote, 'tail' is what a reader or network added, '' is the writer's own. */
export function kind(line) {
  const quote = line.match(/^ ?[\p{L}\p{N}_]{0,3}(>+)( |$)/u);
  if (quote) return quote[1].length > 1 ? 'q2' : 'q1';
  return /^(\.\.\. |--- ?|(---|___) .*| \* Origin:.*)$/.test(line) || /^(\.\.\. |SEEN-BY:)/.test(line) ? 'tail' : '';
}

/** What the writer said, in paragraphs: { text, table }. Quotes, the tail and a name on its own are left out, and so is all
 *  but the start of a message as long as a book. */
export function paragraphs(text) {
  const out = [];
  for (const block of text.slice(0, 50000).split(/\n\s*\n/).slice(0, 500)) {
    const lines = block.split('\n').filter(l => l.trim() && !kind(l) && !/^-=> .* <=-$/.test(l.trim()));
    if (!lines.length || (lines.length === 1 && lines[0].trim().length < 14 && !/[.?!]$/.test(lines[0].trim()))) continue;
    const table = lines.length > 1 && (lines.some(l => /\S {3,}\S/.test(l)) || lines.slice(1).every(l => /^ {2}/.test(l)));
    out.push(table ? { text: lines.join('\n'), table } : { text: lines.map(l => l.trim()).join(' '), table });
  }
  return out;
}

/** Addresses, or found words, that are marked in one line. The rest of it is plain text. */
const MOST_IN_A_LINE = 1000;

/** A line cut into plain text and web addresses: [text, address, text, ...], so every second one is an address. */
export function addresses(line) {
  const out = [];
  let from = 0;
  for (const found of line.matchAll(/https?:\/\/[^\s<>"'`│║|]+/gi)) {
    if (out.length >= 2 * MOST_IN_A_LINE) break;
    const whole = found[0];
    let end = whole.length;
    while ('.,;:!?*_'.includes(whole[end - 1])) end--;               // step by step: a pattern for this can take minutes
    let over = whole.slice(0, end).split(')').length - whole.slice(0, end).split('(').length;
    while (over-- > 0 && whole[end - 1] === ')') end--;              // (see http://a.example/)
    const address = whole.slice(0, end);
    if (!/^https?:\/\/[^/]/i.test(address)) continue;
    out.push(line.slice(from, found.index), address);
    from = found.index + address.length;
  }
  out.push(line.slice(from));
  return out;
}

/** A line cut at the words that were searched for: [text, found, text, ...]. As in the core's search, a word is the start of one. */
export function hits(line, typed) {
  const words = typed.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
  const parts = words.length ? line.split(new RegExp(`(?<![\\p{L}\\p{N}])(${words.sort((a, b) => b.length - a.length).join('|')})`, 'giu')) : [line];
  return parts.length > 2 * MOST_IN_A_LINE ? [line] : parts;
}

/** Up to two letters for a quote mark, as the core makes them: BS for Bill Smith, Bo for Bob. */
export function initials(name) {
  const words = name.replace(/^@+/, '').split('@')[0].split(/[^\p{L}\p{N}]+/u).filter(Boolean);
  return words.length > 1 ? [...words[0]][0] + [...words.at(-1)][0] : [...(words[0] || '')].slice(0, 2).join('');
}

/** A paragraph as quoted lines, no wider than boards show. */
export function quoted(text, who, table) {
  const mark = ` ${initials(who)}> `, lines = [];
  if (table) return text.split('\n').map(l => mark + l);
  let line = '';
  for (const word of text.split(/\s+/)) {
    if (line && (mark + line + ' ' + word).length > 76) { lines.push(line); line = word; } else line += (line && ' ') + word;
  }
  return [...lines, line].map(l => mark + l);
}

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const taken = written => written.match(/^(\d{4})-(\d\d)-(\d\d)(?: (\d\d:\d\d))?/);

/** "28 Dec 21:14", or "28 Dec 2019" for another year than `year`. */
export function short(written, year) {
  const d = taken(written);
  if (!d) return '';
  return `${+d[3]} ${MONTHS[d[2] - 1]} ${+d[1] === year ? d[4] || '' : d[1]}`.trim();
}

export function long(written) {
  const d = taken(written);
  if (!d) return 'No date';
  const day = DAYS[new Date(Date.UTC(d[1], d[2] - 1, d[3])).getUTCDay()];
  return `${day} ${+d[3]} ${MONTHS[d[2] - 1]} ${d[1]}${d[4] ? ', ' + d[4] : ''}`;
}

/** A board's areas as a tree, from the `path` it gave for each: the titles above it, then its own. A node is { key, name, area, kids }.
 *  An area with others in it is one node, both; a folder that is no area has none. An area without a path stands by itself. */
export function areaTree(areas) {
  const top = { key: '', kids: [] }, all = new Map();
  const add = (up, key, name, area) => { const node = { key, name, area, kids: [] }; up.kids.push(node); return node; };
  for (const a of areas) {
    let up = top;
    a.path.forEach((name, n) => {
      const key = a.path.slice(0, n + 1).join('\t'), last = n === a.path.length - 1, here = all.get(key);
      if (last && here?.area) add(up, null, name, a);                      // two of one name in one place
      else if (here) { if (last) here.area = a; up = here; }
      else all.set(key, up = add(up, key, name, last ? a : null));
    });
    if (!a.path.length) add(top, null, a.name, a);
  }
  return top.kids;
}
/** The areas in some branches of that tree, from the top down. */
export const areasIn = nodes => nodes.flatMap(n => [...(n.area ? [n.area] : []), ...areasIn(n.kids)]);
