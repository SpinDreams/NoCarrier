// 1280x700
// A name nobody on the board has written with gets a line under To. It only tells: the letter goes all the same.
await packets(2);
const note = () => words('#wUnknown'), name = who => { type('#wTo', who); $('#wTo').dispatchEvent(new Event('change', { bubbles: true })); };
const area_ = text => { const o = [...$('#wArea').options].find(o => o.text.endsWith(text)); $('#wArea').value = o.value; $('#wArea').dispatchEvent(new Event('change', { bubbles: true })); };
await area('Private mail'); await click('New message'); await until('the writing pane', () => $('#write').offsetParent); same('nothing at first', note(), '');
name('Nobody'); await until('the note', () => note().startsWith('No messages here from Nobody. Some boards'));
type('#wTo', 'Nobod'); same('gone while typing', note(), '');
for (const who of ['corin tarn', 'SysOp', 'Miller', 'someone@example.org', '']) { name(who); await wait(80); same('no note for ' + who, note(), ''); }
name('Skipper'); await until('the note again', () => note().includes('Skipper'));
area_('General chat'); await wait(80); same('to all there is none', note(), ''); area_('Private mail'); await until('and back', () => note().includes('Skipper'));
type('#wSubject', 'Are you there?'); type('#text', 'Hello.'); await click('Save'); await until('it in the outbox', () => words('#status').startsWith('In the outbox'));
await area('Outbox'); await row('Are you there'); await click('Change it'); await until('it is said when opened', () => note().includes('Skipper'));
await done();
