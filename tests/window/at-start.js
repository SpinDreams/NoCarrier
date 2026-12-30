// The call at the start: only when it is ticked, and with no question if it goes wrong.
// packets: OLDMILL.QWK
const { firstCall } = await import('/line.js');
await click('Connect a board');
await until('the question for the line', () => $('.ask__line'));
type('.ask__line', 'https://canal.example/mailer#ABCD2345');
press('Enter');
await until('who it is', () => words('dialog[open] h2') === 'Connect to The Canal Basin?');
await click('Connect');
await until('it is connected', () => words('dialog[open] h2').endsWith('is connected'));
await click('Later');
const before = words('#status');
await firstCall();
same('not ticked, so no call', words('#status'), before);
$('#settings').click();
await until('the settings', () => words('dialog[open] h2') === 'Settings');
const tick = $$('dialog[open] .tick').find(t => t.innerText.includes('when NoCarrier starts')).querySelector('input');
same('it is off at first', tick.checked, false);
tick.click();
await click('Close');
await window.__TAURI__.core.invoke('board_breaks', { what: '/get' });
await firstCall();
same('it went wrong with no question', [words('#status'), !!$('dialog[open]')], ['The Canal Basin: the call ended early', false]);
await firstCall();
same('the next one is well', words('#status'), 'The Canal Basin: 3 new messages, 1 already read');
await done();