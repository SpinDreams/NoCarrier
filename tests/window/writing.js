// 1400x900
// An answer with letters the board has not got.
await packets(1);
await area('Fido');
await row('Recapping an old');
await click('Reply');
await until('the writing pane', () => $('#write').offsetParent);
same('to', words('#wToName'), 'Piet Vandam');
$('#text').value = $('#text').value.split('\n').slice(0, 5).join('\n') + '\n\nThat did it. The new ones were \u20ac4 for ten\u2026 and the clock keeps \u201cbetter\u201d time than I do.\n\nAnn';
$('#text').dispatchEvent(new InputEvent('input', { bubbles: true }));
await until('the letters that change', () => words('#swaps').includes('EUR'));
await until('it is kept', () => words('#writeNote').startsWith('Kept as a draft'));
await done();
