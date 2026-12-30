// 1280x700
// packets: MILLROAD.QWK
// An area that takes public and private messages has a tick for it, and one that is private needs a name.
await packets(1); await area('Landing'); await click('New message'); await until('the writing pane', () => $('#write').offsetParent);
check('the tick', $('#wPrivate').offsetParent && !$('#wPrivate').checked);
type('#wSubject', 'Hello'); type('#text', 'Hello.'); check('To can be typed', !$('#wTo').offsetParent); $('#wPrivate').click(); check('To cannot be typed', $('#wTo').offsetParent);
await click('Save'); await until('it asks who', () => words('dialog[open]').includes('Say who it is to first')); await click('OK');
type('#wTo', 'Hatter'); await click('Save'); await until('it in the outbox', () => words('#status').startsWith('In the outbox'));
await area('Outbox'); await row('Hello'); same('it is private', words('.head__top .you'), 'Private'); await click('Change it'); await until('it is open', () => $('#write').offsetParent);
check('still ticked', $('#wPrivate').checked); same('to', $('#wTo').value, 'Hatter');
await done();
