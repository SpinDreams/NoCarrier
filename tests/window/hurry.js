// 1280x800
// Keys that come faster than the program: nothing waits here between one and the next.
await packets(2);
await area('General chat');
await row('Thursday chat moves');
press('r'); await until('the writing pane', () => $('#write').offsetParent);
type('#text', $('#text').value + 'Quick as you like.');
press('Enter', { ctrlKey: true }); press('s', { ctrlKey: true });
await until('the file is saved', () => words('dialog').includes('OLDMILL.REP'));
await click('OK');

await area('Private mail'); await row('That modem you were');
press('r'); await until('the writing pane', () => $('#write').offsetParent);
type('#text', 'Post it, please.');
press('Enter', { ctrlKey: true }); press('Escape');
await until('two wait', () => words('#waiting') === '2');
check('a letter that was put in the outbox went to Drafts', !$$('.tree__item').find(b => b.innerText.startsWith('Drafts')).innerText.includes('1'));

await area('General chat'); await row('Thursday chat moves');
press('r'); await until('the writing pane', () => $('#write').offsetParent);
type('#text', 'Not yet.');
const count = name => Number($$('.tree__item').find(b => b.innerText.startsWith(name)).innerText.replace(/\D/g, ''));
press('Escape'); press('Enter', { ctrlKey: true });
await until('the writing pane shut', () => !$('#write').offsetParent);
await until('the letter in one place, Drafts or Outbox', () => count('Drafts') + count('Outbox') === 3);
await area('General chat'); await row('Thursday chat moves');
press('r'); await until('the writing pane', () => $('#write').offsetParent);
type('#text', 'Not yet either.');
press('Escape'); await Promise.resolve(); await Promise.resolve(); await Promise.resolve(); await Promise.resolve(); press('Enter', { ctrlKey: true });
await until('the writing pane shut', () => !$('#write').offsetParent);
await until('that one in one place too', () => count('Drafts') + count('Outbox') === 4);

// Only the lines that change are drawn again, and they are the letter.
await area('General chat'); await row('Thursday chat moves');
press('r'); await until('the writing pane', () => $('#write').offsetParent);
const box = $('#text'), paint = $('#paint'), lines = n => Array.from({ length: n }, (_, i) => i % 3 ? ` Ju> line ${i}` : '').join('\n');
const like = what => check('the colours are not the letter: ' + what, paint.textContent === box.value + '\n');
type('#text', lines(1500) + '\n\nHello.'); like('a long letter');
const first = paint.firstChild, last = paint.children[1501];
type('#text', lines(1500) + '\n\nHello there.'); like('one line changed');
check('the other lines were drawn again', paint.firstChild === first && !last.isConnected);
type('#text', 'New\n' + box.value); like('a line put in first');
type('#text', box.value.split('\n').filter((_, i) => i < 400 || i > 700).join('\n')); like('a piece taken out');
type('#text', lines(2600)); like('more lines than are coloured');
type('#text', lines(2600) + '\nThe end'); like('the last of them changed');
type('#text', lines(3)); like('nearly all taken out');
type('#text', ''); like('all taken out');
type('#text', 'A price of 5 \u20ac\nand no more'); await until('the marked letter', () => paint.querySelector('.swap')); like('a letter the board has not got');
type('#text', 'A price of 5\nand no more'); await until('no mark', () => !paint.querySelector('.swap')); like('without it');
await done();
