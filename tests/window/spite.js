// What somebody might post to do harm: every one of them opens, and the window goes on.
await packets(3);
await click('Open packet');
await until('the packet of spite', () => words('#status').startsWith('Spite opened'));
for (const subject of ['Brackets', 'Lines', 'Colours']) {
  await row(subject);
  await until(`"${subject}" open`, () => words('.head h2') === subject);
  check(`"${subject}" is more than a page can take`, $$('.letter *').length < 41000 && $$('.letter > span').length <= 20000);
}
check('the window failed', !$('.guru'));
await row('Lines');
await until('the lines', () => words('.head h2') === 'Lines');
check('it does not say how much is left', words('.unshown').startsWith('145,000 more lines not shown here'));
await click('Reply');
await until('the writing pane', () => $('#write').offsetParent);
await click('Discard');
await row('Far away');
await until('the address', () => $('.address'));
$('.address').click();
await until('the question', () => $('dialog[open]'));
check('the question does not say where it goes', $('dialog[open] b').innerText === 'good.example');
const box = $('dialog[open]');
check('the question is taller than the window', box.scrollHeight <= box.clientHeight + 1 && box.getBoundingClientRect().bottom <= innerHeight);
check('the window failed', !$('.guru'));
await done();
