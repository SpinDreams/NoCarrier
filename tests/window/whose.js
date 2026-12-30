// 1400x900
// packets: OLDMILL.QWK MILLROAD.QWK MILLROAD.QWK MILLROAD.QW1
// Another board with a short name we know: the member says whose it is, once, and nothing is mixed.
await packets(1);
const boards = () => $$('.tree__board .tree__name').map(e => e.innerText), asked = () => words('dialog[open]').startsWith('Is this the same board?');
await click('Open packet'); await until('it asks', asked);
same('what is not the same', $$('.whose strong').map(x => x.innerText), ['Mill Road BBS', 'Hatter']);
same('the first answer', words('dialog[open] .primary'), 'Another board');
await click('Cancel'); await wait(100);
same('nothing came', boards(), ['The Old Mill']);
// two at once: what is said of the first holds for the second
const both = [...await window.__TAURI__.core.invoke('open_packets', {}), ...await window.__TAURI__.core.invoke('open_packets', {})];
same('both wait', both.map(c => !!c.unsure), [true, true]);
window.heard.packets({ payload: both });
await until('it asks again', asked); await click('Another board');
await until('both boards', () => boards().length === 2);
check('it asked twice', !$('dialog[open]'));
same('the boards', boards(), ['Mill Road BBS', 'The Old Mill']);
await until('the list', () => $$('.rows .row').length === 2);
check('all of it came', words('#status').startsWith('2 packets opened: 2 new messages'));
// replies: both would be OLDMILL.REP
await click('New message'); await until('the writing pane', () => $('#write').offsetParent);
type('#wSubject', 'Hello'); type('#text', 'Hello.'); await click('Save'); await until('it in the outbox', () => words('#status').startsWith('In the outbox for Mill Road'));
await click('Save replies'); await until('it warns', () => words('dialog[open]').includes('The Old Mill takes its replies in OLDMILL.REP as well'));
await click('Go on'); await until('the file', () => words('dialog[open]').includes('for Mill Road BBS in OLDMILL.REP')); await click('OK');
await done();
