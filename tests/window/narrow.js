// 720x480
// The smallest window there can be, and the lines of a long letter.
await packets(2);
await area('General chat');
await row('Thursday chat moves');
const over = () => { const at = $$('.top button, .top input').filter(b => b.offsetParent).map(b => [b.id, b.getBoundingClientRect()]);
  return at.flatMap(([a, x], n) => at.slice(n + 1).filter(([, y]) => x.right > y.left + .5 && y.right > x.left + .5).map(([b]) => `${a} over ${b}`)).concat(at.filter(([, x]) => x.right > innerWidth).map(([a]) => a + ' off the edge')); };
same('what is in the way in the top bar', over(), []);
const tipOf = name => { const b = $$('.tree__item').find(x => x.innerText.startsWith(name)); b.dispatchEvent(new MouseEvent('mouseenter')); return b.title; };
same('the tip of a name that is cut', tipOf('Fido'), 'Fido: Retro computers');
same('the tip of one that is not', tipOf('ANSI art'), '');
await click('Reply');
await until('the writing pane', () => $('#write').offsetParent);
type('#text', 'It was a quiet night at the mill and nobody came to the room at all, not even the cat from next door. '.repeat(30));
await wait(100);
const box = $('#text'), paint = $('#paint');
same('the width of the lines', box.clientWidth, paint.clientWidth);
same('the height of the letter', box.scrollHeight, paint.scrollHeight);
check('the letter is wider than the window', $('.ed').getBoundingClientRect().right <= innerWidth);
check('To has no room', $('#wToName').offsetWidth > 120);
check('Area is off the edge', $('#wPlace').offsetParent && $('#wPlace').getBoundingClientRect().right <= innerWidth);
await click('Save');
await until('it in the outbox', () => words('#status').startsWith('In the outbox'));
same('what is in the way with a reply waiting', over(), []);
await done();
