// 1400x900
// packets: OLDMILL.QWK MILLROAD.QWK
// Said to be the same board; two boards of one name; and the bottom line.
await packets(1);
check('the version', /^NoCarrier \d+\.\d+\.\d+ · reframe\.foo$/.test(words('.status > :first-child')));
const status = $('#status').getBoundingClientRect(); check('what happened is on the right', innerWidth - status.right < 20 && getComputedStyle($('#status')).textAlign === 'right');
const invoke = window.__TAURI__.core.invoke; let opened = '';
window.__TAURI__.core.invoke = async (command, args) => command === 'open_address' ? void (opened = args.address) : invoke(command, args);
$('#site').click(); same('the link', opened, 'https://reframe.foo');
const boards = () => $$('.tree__board .tree__name').map(e => e.innerText);
await click('Open packet'); await until('it asks', () => words('dialog[open]').startsWith('Is this the same board?')); await click('Same board');
await until('it is in the one board', () => $$('.tree__item').some(x => x.innerText.trim().startsWith('Landing')));
same('the board', boards(), ['Mill Road BBS']);
// two people on one board
const kept = window.__TAURI__.core.invoke;
window.__TAURI__.core.invoke = async (command, args) => {
  const got = await kept(command, args);
  return command === 'call' && args.name === 'boards' ? [...got, { ...got[0], id: 99, member: 'Ben Example', areas: [], pages: [] }] : got;
};
window.heard.packets({ payload: [{ file: 'X.QWK', taken: { board: 1, name: 'Mill Road BBS', new: 0, had: 1, damaged: false, back: 0 } }] });
await until('both are told apart', () => boards().length === 2);
same('their names', boards(), ['Mill Road BBS (Ann Example)', 'Mill Road BBS (Ben Example)']);
await done();
