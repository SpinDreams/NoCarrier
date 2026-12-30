// 1400x900
// A new message: where it goes, who may read it, a subject an old board cuts, and changing one's mind.
document.documentElement.dataset.look = 'light';
await packets(2);
await area('Main Board');
await click('New message'); await until('the writing pane', () => $('#write').offsetParent);
same('to', [words('#wToName'), !!$('#wTo').offsetParent], ['All', false]);
same('the keyboard', document.activeElement.id, 'wSubject');
same('where', $('#wArea').selectedOptions[0].text, 'Main Board');
const stops = $$('#write input, #write select, #write textarea, #write button').filter(x => x.offsetParent && !x.disabled).map(x => x.id);
same('Tab goes on from Subject', stops[stops.indexOf('wSubject') + 1], 'text');
const red = () => $('#wSubject').ariaInvalid === 'true', long = 'A subject a good deal longer than a header holds';
same('how long it may be', words('#wMost'), '(Max 25 Chr)');
type('#wSubject', long.slice(0, 25)); check('red at 25', !red()); type('#wSubject', long.slice(0, 26)); check('not red at 26', red());
type('#wSubject', long); type('#text', 'Hello everybody.');
const choose = text => { const o = [...$('#wArea').options].find(o => o.text.endsWith(text)); $('#wArea').value = o.value; $('#wArea').dispatchEvent(new Event('change', { bubbles: true })); };
choose('General chat'); same('a board with room for it', [red(), words('#wMost')], [false, '']); choose('E-Mail'); check('red again', red());
await click('Save'); await until('it says what is missing', () => words('dialog[open]').includes('Say who it is to first')); await click('OK');
choose('Main Board'); check('no notice under the letter', !$('#swaps').offsetParent);
await click('Keep as draft'); await until('the draft is counted', () => $$('.tree__item').some(x => x.innerText.replace(/\s+/g, ' ').trim() === 'Drafts 1'));
await area('Drafts'); await row('A subject a good deal'); same('it is to all', words('.head__top + .facts strong'), 'All'); await click('Carry on writing');
await until('it is open', () => $('#write').offsetParent); same('still to all', words('#wToName'), 'All');
await click('Discard'); await click('Throw it away');
await until('it is gone', () => $$('.tree__item').some(x => x.innerText.trim() === 'Drafts'));
await area('Main Board'); await click('New message'); type('#wSubject', long); type('#text', 'Hello everybody.');
await done();
