// A board is connected by the line from its page, its mail comes, a letter goes, and it is disconnected.
// packets: OLDMILL.QWK
await packets(1);
same('no call yet', words('#carrier'), 'Offline (No Carrier)');
await click('Get and Send');                                  // nothing is connected: it offers to
await until('the question for the line', () => $('.ask__line'));
check('the line has the keyboard', document.activeElement === $('.ask__line'));
for (const [bad, why] of [['hello', 'Copy the whole line'], ['http://canal.example/mailer#ABCD2345', 'no protection'], ['https://canal.example/mailer#WRONG', 'has run out']]) {
  type('.ask__line', bad);
  press('Enter');
  await until(`what is wrong with ${bad}`, () => words('.ask__wrong').includes(why));
  check('it ends in one full stop', /[^.]\.$/.test(words('.ask__wrong')));
  same('what was typed is still there', $('.ask__line').value, bad);
}
type('.ask__line', ' https://canal.example/mailer#ABCD2345\n');
await click('Connect');
await until('who it is', () => words('dialog[open] h2') === 'Connect to The Canal Basin?');
for (const what of ['canal.example', 'ANN EXAMPLE', 'TRIAL', 'marked read on the board']) check(`it says ${what}`, words('dialog[open]').includes(what));
check('no warning with https', !$('dialog[open] .ask__wrong'));
await click('Connect');
await until('it is connected', () => words('dialog[open] h2') === 'The Canal Basin is connected');
await click('Get and Send');
await until('the mail', () => words('#status') === 'The Canal Basin: 3 new messages, 1 already read');
same('after the call', [words('#carrier'), words('#callName')], ['Offline (No Carrier)', 'Get and Send']);
await area('Lock keepers');
check('what the member wrote on the board is read', !$$('.rows .row').find(r => r.textContent.includes('Is the lock open?')).ariaLabel.startsWith('unread'));
check('and the new one is not', $$('.rows .row').find(r => r.textContent.includes('Low water')).ariaLabel.startsWith('unread'));
await area('日本 garden');
await row('日本の水門');
check('every letter came', words('#page').includes('日本 has locks as well 🙂'));
await click('Reply');
await until('the writing pane', () => $('#write').offsetParent);
same('the button', words('#post'), 'Save/Send');
type('#text', 'Ours are smaller. 門');
check('no letter is swapped', !$('#swaps').offsetParent);
await click('Save/Send');
await until('whether to send it', () => words('dialog[open] h2') === 'Connect to The Canal Basin and send it now?');
await click('Keep in the Outbox');
await until('it waits', () => words('#going') === '1');
same('by hand has none', words('#waiting'), '');
press('F5');
await until('it went', () => words('#status') === 'The Canal Basin: 1 reply sent, nothing new');
same('the board has it', await window.__TAURI__.core.invoke('board_has'), ['Re: 日本の水門']);
same('nothing waits', words('#going'), '');
await area('Sent');
await row('日本の水門');
$$('.tree__cog').find(x => x.title.includes('Canal')).click();
await until('the cog', () => words('dialog[open] h2') === 'The Canal Basin');
check('where it is connected', words('dialog[open]').includes('canal.example') && !words('dialog[open]').includes('Not yet'));
await click('Disconnect');
await until('is it sure', () => words('dialog[open] h2') === 'Disconnect The Canal Basin?');
await click('Disconnect');
await until('it is off', () => words('#status') === 'The Canal Basin is disconnected');
await area('日本 garden');
check('its mail is still here', $$('.rows .row').length === 1);
await done();