// 1400x900
// The bar under a message: colour on and off at the same size, and how large it is.
await packets(1); await area('ANSI art'); await row('The mill at night'); await until('the picture', () => $('.letter.screen .solid'));
const size = () => { const r = $('.letter.screen span').getBoundingClientRect(), l = $('.letter').getBoundingClientRect(); return [l.width, l.height, r.left, r.top, getComputedStyle($('.letter')).font].join(); };
const colours = () => new Set($$('.letter span').map(s => s.className.split(' ')[0])).size;
const text = $('.letter').textContent, was = size();
check('many colours', colours() > 3);
$('#colour').click(); await until('no colour', () => $('#colour').ariaPressed === 'false');
same('the same size without colour', size(), was); same('one colour', colours(), 1); same('the same words', $('.letter').textContent, text); check('blocks are still drawn', $('.solid'));
const pick = async z => { $('#zoom').value = z; $('#zoom').dispatchEvent(new Event('change')); await wait(50); };
for (const z of [75, 125, 150, 200]) {
  await pick(z); const plain = size(); same('letters at ' + z, parseFloat(getComputedStyle($('.letter')).fontSize), 16 * z / 100);
  $('#colour').click(); await wait(50); same('colour at ' + z, size(), plain); same('the box says', $('#zoom').value, String(z)); $('#colour').click(); await wait(50);
}
check('all of a wide page can be reached', $('#page').getBoundingClientRect().right <= $('#msg').getBoundingClientRect().right + 1);
await area('General chat'); await row('Thursday chat moves'); await until('a message of words', () => $('.letter:not(.screen)'));
same('words are twice as large', parseFloat(getComputedStyle($('.letter')).fontSize), 30); check('no colour to turn off', !$('#colour'));
const key = k => document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: k, ctrlKey: true, bubbles: true, cancelable: true }));
key('-'); same('smaller', $('#zoom').value, '150'); key('+'); key('+'); same('no larger than the largest', $('#zoom').value, '200'); key('0'); same('as it was', $('#zoom').value, '100');
same('kept', [JSON.parse(localStorage.getItem('nocarrier')).zoom, JSON.parse(localStorage.getItem('nocarrier')).colour], [100, false]);
await area('ANSI art'); await row('The mill at night'); await until('the picture', () => $('.letter.screen .solid')); await pick(125); $('#colour').click(); await wait(100);
document.documentElement.dataset.look = 'dark';
await done();
