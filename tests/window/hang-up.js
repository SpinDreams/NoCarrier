// While a board is called: the line below says so, the button hangs up, and the window can be used. And the call at the start.
// packets: OLDMILL.QWK
const real = window.__TAURI__.core.invoke, asked = [];
let answer;
window.__TAURI__.core.invoke = (name, args) => {
  asked.push(name);
  return name === 'call_board' ? new Promise(done => { answer = done; }) : real(name, args);
};
await packets(1);
await click('Connect a board');
await until('the question for the line', () => $('.ask__line'));
type('.ask__line', 'https://canal.example/mailer#ABCD2345');
press('Enter');
await until('who it is', () => words('dialog[open] h2') === 'Connect to The Canal Basin?');
await click('Connect');
await until('it is connected', () => words('dialog[open] h2').endsWith('is connected'));
await click('Get and Send');
await until('it is on the line', () => words('#carrier') === 'Online (Carrier Detected)');
same('the tone moves', ['.carrier__tone', '.carrier__none'].map(p => $(p).getClientRects().length > 0), [true, false]); check('it runs', $('.carrier__tone').getAnimations().length === 1);
same('the button', words('#callName'), 'Hang up');
await area('General chat');
await row('Thursday chat');
check('mail can be read meanwhile', words('#page').includes('The usual room'));
press('F5');                                                  // does not hang up
await settled();
check('F5 leaves the call alone', !asked.includes('hang_up'));
await click('New message');
await until('the writing pane', () => $('#write').offsetParent);
type('#wSubject', 'Meanwhile');
type('#text', 'Written while it rang.');
await click('Hang up');
await until('it hung up', () => asked.includes('hang_up'));
answer({ board: 2, name: 'The Canal Basin', sent: 0, waits: 0, refused: 0, new: 0, left: 0, wrong: 'You hung up', unknown: false });
await until('it is off the line', () => words('#carrier') === 'Offline (No Carrier)');
same('the line is flat', ['.carrier__tone', '.carrier__none'].map(p => $(p).getClientRects().length > 0), [false, true]);
same('no question about it', [!!$('dialog[open]'), words('#status')], [false, 'The Canal Basin: you hung up']);
same('what is being written is still there', $('#text').value, 'Written while it rang.');
await click('Keep as draft');
await until('it is kept', () => words('#status') === 'Kept in Drafts');
await done();