// 1280x700
// Who a letter is to and where it goes: a reply is settled, a forward stays on its board, and only private mail asks for a name.
await packets(2);
const writing = () => until('the writing pane', () => $('#write').offsetParent), seen = id => !!$(id).offsetParent;
const area_ = text => { const o = [...$('#wArea').options].find(o => o.text.endsWith(text)); $('#wArea').value = o.value; $('#wArea').dispatchEvent(new Event('change', { bubbles: true })); };
const settledAs = (to, place) => same('to and area as words', [words('#wToName'), words('#wPlace'), seen('#wTo'), seen('#wArea'), seen('#wPrivate')], [to, place, false, false, false]);
await area('General chat'); await row('Re: What are you all reading'); press('r'); await writing(); settledAs('Corin Tarn', 'General chat');
type('#text', 'Yes.'); await click('Save'); await until('it in the outbox', () => words('#status').startsWith('In the outbox'));
await area('Outbox'); await row('Re: What'); same('to', words('.head__top + .facts strong'), 'Corin Tarn'); await click('Change it'); await writing();
settledAs('Corin Tarn', 'General chat'); same('its name', words('#writeTitle'), 'Reply'); await click('Keep as draft');

// a private message has one way to be answered
await area('General chat'); await row('Re: What are you all reading'); check('no Private reply in public', $('#replyPriv'));
await area('Private mail'); await row('That modem'); await until('the message', () => words('#msg h2').startsWith('That modem'));
check('Private reply on a private message', !$('#replyPriv') && $('#reply') && $('#forward')); press('r'); await writing(); settledAs('Corin Tarn', 'Private mail'); await click('Discard');

// a forward: only its own board, also when it is opened again, and a name only for private mail
await area('General chat'); await row('Thursday chat moves'); press('f'); await writing();
const places = () => [...$('#wArea').options].map(o => o.text), own = places();
check('another board is offered: ' + own, !own.some(x => /Main Board|E-Mail/.test(x)) && own.includes('ANSI art') && own.some(x => x.endsWith('Private mail')));
same('to all', [words('#wToName'), seen('#wTo')], ['All', false]);
area_('Private mail'); check('no name to type', seen('#wTo')); await click('Save'); await until('it asks who', () => words('dialog[open]').includes('Say who it is to first')); await click('OK');
type('#wTo', 'Wren'); area_('General chat'); same('to all again', [words('#wToName'), seen('#wTo')], ['All', false]); area_('Private mail'); same('the name is still there', $('#wTo').value, 'Wren');
await click('Keep as draft'); await area('Drafts'); await row('Fwd: Thursday'); await click('Carry on writing'); await writing();
same('as it was', [words('#writeTitle'), $('#wTo').value, places()], ['Forward', 'Wren', own]);

// a name chosen from the list comes as a key with no name
$('#wTo').dispatchEvent(new Event('keydown', { bubbles: true, cancelable: true })); await wait(50); check('Guru Meditation', !$('dialog[open]'));
await click('Keep as draft');

// a new message goes to any board
await area('General chat'); await click('New message'); await writing(); check('only one board', places().some(x => x === 'Main Board') && places().includes('ANSI art'));
area_('Private mail'); type('#wTo', 'Wren');
await done();
