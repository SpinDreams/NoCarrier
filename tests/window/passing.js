// 1400x900
// Passing a message on, saving one as text, a signature, taglines, and the keys.
await packets(1);
$('#settings').click(); await until('the settings', () => $('dialog[open] textarea'));
type('dialog[open] textarea', 'Ann, from the hill');
await click('Close');
await area('General chat'); await row('Thursday chat moves'); await until('the message', () => words('#msg h2').startsWith('Thursday'));
$('#msg [aria-label^="Save as a text"]').click(); await until('it is saved', () => words('#status') === 'Saved The Old Mill - Thursday chat moves to 20 00.txt');
$('#rows').focus(); press('F1'); await until('the keys', () => words('dialog[open]').includes('Read on')); await click('Close');
$('#rows').focus(); press('f'); await until('the writing pane', () => $('#write').offsetParent);
same('its name', words('#writeTitle'), 'Forward');
same('the subject', $('#wSubject').value, 'Fwd: Thursday chat moves to 20:00');
check('who wrote it', $('#text').value.includes('* Written by Juniper to All'));
check('signed', $('#text').value.trimEnd().endsWith('Ann, from the hill'));
await until('names to choose from', () => $$('#names option').some(o => o.value === 'Corin Tarn'));
await click('Tagline'); const one = $('#text').value;
await click('Tagline'); const two = $('#text').value;
check('one tagline, and another in its place', one !== two && two.match(/^\.\.\. /gm).length === 1 && one.match(/^\.\.\. /gm).length === 1);
same('to', [words('#wToName'), !!$('#wTo').offsetParent], ['All', false]); await click('Save'); await until('the outbox', () => $$('.tree__item').some(x => x.innerText.replace(/\s+/g, ' ').trim() === 'Outbox 1'));
await area('General chat'); await row('Thursday chat moves'); $('#reply').click(); await until('the answer', () => $('#write').offsetParent && words('#writeTitle') === 'Reply');
check('the cursor is before the signature', $('#text').value.slice($('#text').selectionStart).trim() === 'Ann, from the hill');
await done();