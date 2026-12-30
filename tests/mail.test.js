import assert from 'node:assert/strict';
import { test } from 'node:test';
import { addresses, areasIn, areaTree, arrange, DEEPEST, guides, hits, initials, kind, long, paragraphs, quoted, short } from '../ui/mail.js';

const row = (id, parent, written, more = {}) => ({ id, parent, written, from: 'Bob', to: 'All', subject: 'Tea', read: true, ...more });
const ids = entries => entries.map(e => e.row.id);

const TALK = [
  row(1, null, '2026-12-01 10:00', { subject: 'Tea' }),
  row(2, null, '2026-12-02 10:00', { subject: 'Boats', from: 'Ann' }),
  row(3, 1, '2026-12-03 10:00', { subject: 'Re: Tea', read: false }),
  row(4, 3, '2026-12-05 10:00', { subject: 'Re: Tea', read: false }),
  row(5, 1, '2026-12-04 10:00', { subject: 'Re: Tea' }),
];

test('threads stand in the order of their newest message, answers under what they answer', () => {
  const view = { threads: true, sort: 'written', dir: -1 };
  assert.deepEqual(ids(arrange(TALK, view)), [1, 3, 4, 5, 2]);
  assert.deepEqual(ids(arrange(TALK, { ...view, dir: 1 })), [2, 1, 3, 4, 5]);
  assert.deepEqual(arrange(TALK, view).map(e => e.depth), [0, 1, 2, 1, 0]);
  assert.deepEqual(guides(arrange(TALK, view)[2]), [true, false]);
});

test('a folded thread says what is in it', () => {
  const [top, ...rest] = arrange(TALK, { threads: true, sort: 'written', dir: -1, shut: new Set([1, 2]) });
  assert.deepEqual([top.shut, top.hidden, top.hiddenUnread, ids(rest)], [true, 3, 2, [2]]);
  assert.equal(rest[0].shut, false, 'a message with no answers cannot be folded');
});

test('flat lists sort by each heading', () => {
  const by = (sort, dir) => ids(arrange(TALK, { threads: false, sort, dir }));
  assert.deepEqual(by('written', -1), [4, 5, 3, 2, 1]);
  assert.deepEqual(by('from', 1), [2, 1, 3, 4, 5]);
  assert.deepEqual(by('subject', 1), [2, 1, 3, 4, 5]);
});

test('an answer whose original is not here stands on its own', () => {
  assert.deepEqual(ids(arrange([row(7, 99, '2026-12-01 10:00')], { threads: true, sort: 'written', dir: 1 })), [7]);
});

test('a thread fifty thousand answers deep is drawn, and quickly', () => {
  const deep = Array.from({ length: 50_000 }, (_, n) => row(n + 1, n || null, '2026-12-01 10:00'));
  const start = performance.now(), entries = arrange(deep, { threads: true, sort: 'written', dir: -1 });
  assert.equal(entries.length, 50_000);
  assert.equal(guides(entries.at(-1)).length, DEEPEST);
  assert.ok(performance.now() - start < 2000);
});

test('lines are told apart', () => {
  assert.deepEqual([' Bo> yes', '> yes', ' BS>> older', 'a -> b', '--- MultiMail', '---', '... A tagline', ' * Origin: here (1:2/3)', '--------', 'Hello'].map(kind),
    ['q1', 'q1', 'q2', '', 'tail', 'tail', 'tail', 'tail', '', '']);
});

test('paragraphs are what the writer said', () => {
  const text = '-=> Ann wrote to Bob <=-\n\n An> Which one?\n\nThe small one, by the\ndoor.\n\n  Part   Size\n  C1     47uF\n\nBob\n\n--- MultiMail';
  assert.deepEqual(paragraphs(text), [{ text: 'The small one, by the door.', table: false }, { text: '  Part   Size\n  C1     47uF', table: true }]);
});

test('web addresses are found without what stands around them', () => {
  assert.deepEqual(addresses('See https://example.org/a_(b). Or (http://example.org/x), or https:// alone'),
    ['See ', 'https://example.org/a_(b)', '. Or (', 'http://example.org/x', '), or https:// alone']);
  assert.deepEqual(addresses('javascript:alert(1) file:///c:/x'), ['javascript:alert(1) file:///c:/x']);
});

test('a paragraph is quoted in lines a board can show', () => {
  assert.deepEqual([initials('Bill Smith'), initials('Bob'), initials('@some_body@lemmy.example'), initials('?')], ['BS', 'Bo', 'sb', '']);
  const lines = quoted('word '.repeat(40).trim(), 'Bob', false);
  assert.ok(lines.length > 1 && lines.every(l => l.startsWith(' Bo> word') && l.length <= 76));
  assert.deepEqual(quoted('a   b\nc   d', 'Bob', true), [' Bo> a   b', ' Bo> c   d']);
});

test('dates are short in a list and whole over a message', () => {
  assert.deepEqual([short('2026-12-28 21:14', 2026), short('2019-12-08 21:14', 2026), short('', 2026)], ['28 Dec 21:14', '8 Dec 2019', '']);
  assert.deepEqual([long('2026-12-28 21:14'), long('')], ['Mon 28 Dec 2026, 21:14', 'No date']);
});

test('words that were searched for', () => {
  assert.deepEqual(hits('Mills and a windmill, Miller', 'mill'), ['', 'Mill', 's and a windmill, ', 'Mill', 'er']);
  assert.deepEqual(hits('Zoë (1+1)', '"zoë" 1+'), ['', 'Zoë', ' (', '1', '+', '1', ')']);
  assert.deepEqual(hits('As it was', ' '), ['As it was']);
});

test('nothing a stranger writes takes long', () => {
  const began = Date.now();
  assert.equal(addresses('See http://a.example/' + ')'.repeat(200000))[1], 'http://a.example/');
  assert.equal(addresses('See http://a.example/' + '.'.repeat(200000) + 'x').length, 3);
  assert.deepEqual(addresses('(see http://a.example/x_(y))').slice(0, 2), ['(see ', 'http://a.example/x_(y)']);
  const rows = Array.from({ length: 200000 }, (_, n) => ({ id: n + 1, parent: n ? 1 : null, from: 'Bob', to: 'All', subject: 'Re: One', written: '2026-12-29 10:00', read: true }));
  assert.equal(arrange(rows, { threads: true, sort: 'written', dir: 1 }).length, rows.length);
  assert.ok(addresses('http://a.example '.repeat(60000)).length < 3000);
  assert.deepEqual(hits('a '.repeat(500000), 'a').length, 1);
  assert.ok(paragraphs('Word and words.\n\n'.repeat(60000)).length <= 500);
  assert.ok(Date.now() - began < 3000);
});

test('areas stand in the folders their board gave, and one can be a folder too', () => {
  const area = (id, ...path) => ({ id, name: 'n' + id, path }), all = [area(1, 'A', 'x'), area(2, 'B'), area(3, 'A'), area(4, 'B', 'x'), area(5, 'A', 'x'), area(6)];
  const tree = areaTree(all), show = nodes => nodes.map(n => `${n.name}:${n.area?.id ?? '-'}(${show(n.kids)})`).join(' ');
  assert.equal(show(tree), 'A:3(x:1() x:5()) B:2(x:4()) n6:6()');
  assert.deepEqual(areasIn(tree).map(a => a.id), [3, 1, 5, 2, 4, 6]);
  assert.equal(show(areaTree([area(1, 'Only', 'here')])), 'Only:-(here:1())');
});
