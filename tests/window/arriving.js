// 1400x900
// Packets dropped on the window, good and bad, and taking a board off the computer.
await packets(2);
const board = 1, taken = more => ({ board, name: 'The Old Mill', new: 0, had: 16, damaged: false, back: 0, ...more });
window.heard.packets({ payload: [{ file: 'HOLIDAY.JPG', wrong: 'That file is not a packet' }] });
await until('the bad one is named', () => words('dialog[open]').includes('HOLIDAY.JPG was not opened')); await click('OK');
window.heard.packets({ payload: [{ file: 'OLDMILL.QWK', taken: taken({ damaged: true, back: 2 }) }] });
await until('letters that came back', () => words('dialog[open]').includes('2 letters went back to Drafts')); await click('OK');
await until('the damaged one', () => words('dialog[open]').includes('Part of a packet was damaged')); await click('OK');
window.heard['tauri://drag-enter']({}); check('it says to drop', document.body.classList.contains('over')); window.heard['tauri://drag-leave']({});
const harbour = $$('.tree__board').find(b => b.innerText.includes('Harbour'));
harbour.querySelector('.tree__cog').click(); await until('about the board', () => words('dialog[open]').includes('Packet name'));
await click('Remove from this computer'); await until('it asks again', () => words('dialog[open]').includes('cannot be brought back')); await click('Remove it');
await until('it is gone', () => $$('.tree__board').length === 1);
$('.tree__cog').click(); await until('about the other', () => words('dialog[open]').includes('Miller'));
await done();