// 1400x900
// packets: MILLROAD.QWK MILLROAD.QW2 MILLROAD.QW3
// A board with a new SysOp is likely the same one, also when two here have its name. And one board alone is not its own twin.
await packets(1);
const write = async subject => {
  await click('New message'); await until('the writing pane', () => $('#write').offsetParent);
  type('#wSubject', subject); type('#text', 'Hello.'); await click('Save'); await until('it in the outbox', () => words('#status').startsWith('In the outbox'));
};
await write('One'); await click('Save replies'); await until('the file', () => words('dialog[open]').includes('Your replies are saved')); await click('OK');
await area('Landing'); await write('Two');
await click('Save replies'); await click('Yes, leave them out');
await until('the second file, with no question between', () => words('dialog[open]').includes('Your replies are saved')); await click('OK');
const asked = () => words('dialog[open]').startsWith('Is this the same board?'), bold = () => $$('.whose strong').map(x => x.innerText);
await click('Open packet'); await until('it asks', asked);
same('the likely answer', words('dialog[open] .primary'), 'Same board'); same('what is new', bold(), ['Heron']);
await click('Another board');
await until('both by their SysOps', () => $$('.tree__board').length === 2);
same('their names', $$('.tree__board .tree__name').map(e => e.innerText).sort(), ['Mill Road BBS (Hatter)', 'Mill Road BBS (Heron)']);
await click('Open packet'); await until('it asks again', asked);
check('the likely answer with two', words('dialog[open] .primary').startsWith('Same as Mill Road BBS (H')); same('only the SysOp is new', bold(), ['Wren']);
await click('Same as Mill Road BBS (Heron)');
await until('it is that one', () => $$('.tree__board .tree__name').some(e => e.innerText === 'Mill Road BBS (Wren)'));
same('boards', $$('.tree__board').length, 2);
await done();
