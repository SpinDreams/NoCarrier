// 1280x800
// Deleting and writing at the same moment, with a core that is slow to answer: neither spoils the other.
await packets(3);
const list = () => $$('.rows .row');
const hit = async (r, more = {}, x = 700) => { const b = r.getBoundingClientRect(); r.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: b.left + x, clientY: b.top + b.height / 2, ...more })); $('#rows').focus(); await wait(150); };
const asked = () => until('the question', () => words('dialog[open]'));

// a slow core, with keys pressed twice
await area('General chat');
const tauri = window.__TAURI__.core, quick = tauri.invoke; let held = '';
tauri.invoke = async (command, args) => { if (args?.name && args.name === held) await wait(600); return quick(command, args); };
let left = parseInt(words('#listCount').match(/(\d+) message/)[1], 10);
await hit(list()[0]); held = 'delete';
press('Delete'); await until('the question', () => $('dialog[open]')); await click('Delete'); press('Delete'); await wait(100); check('Del asked again while it was deleting', !$('dialog[open]'));
await until('one less', () => words('#listCount').includes(`${left - 1} message`)); await until('the next is open', () => $('.head h2')); await wait(200);

// R and at once Del: the letter wins, and can be kept
$('#rows').focus(); held = 'answer'; press('r'); press('Delete'); await wait(50); check('Del asked while an answer was opening', !$('dialog[open]'));
await until('the writing pane', () => $('#write').offsetParent); type('#text', 'Still here.'); await click('Save'); await until('the outbox', () => $$('.tree__item').some(x => /Outbox\s*1/.test(x.innerText)));

// a letter that is in a saved file: the question says the board may have it
held = ''; await click('Save replies'); await click('OK'); await area('Outbox'); await hit(list()[0]); press('Delete'); await asked();
check('it does not speak of the file', words('dialog[open]').includes('file of replies you saved')); check('it says it was not sent', !words('dialog[open]').includes('not been sent'));
await click('Keep'); same('the keyboard after Keep', document.activeElement.id, 'rows');

// a letter cannot be opened while it is being deleted
await until('no question', () => !$('dialog')); await wait(200); held = 'drop_letters'; press('Delete'); await until('the question', () => $('dialog[open]')); await click('Delete'); named('Change it')?.click(); await until('it is gone', () => words('#status').startsWith('Deleted 1 letter')); held = '';
await wait(200); check('the deleted letter was opened', !$('#write').offsetParent);

// a letter that could not be kept does not hold up the next
await click('New message'); type('#text', 'No subject.'); type('#wSubject', ''); await click('Save'); await until('what is missing', () => words('dialog[open]').includes('subject')); await click('OK');
await until('no question', () => !$('dialog')); await click('Discard'); await click('Throw it away'); await until('the pane is away', () => !$('#write').offsetParent);
await area('General chat'); await hit(list()[0]); press('r'); await until('the writing pane', () => $('#write').offsetParent); press('Escape'); await until('it closes', () => !$('#write').offsetParent);
check('the old fault came again', !$('dialog[open]'));

// folding with something unread at the top: it is shown, and stays unread
await until('all threads', () => $('.row .fold')); const top = list().find(r => r.querySelector('.fold')), id = top.id; await hit(top); press('u'); await wait(150); await hit(list()[list().findIndex(r => r.id === id) + 1]);
const mark = $('#' + id + ' .fold').getBoundingClientRect(); $('#' + id + ' .fold').dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: mark.left + 3, clientY: mark.top + 5 })); await wait(300);
check('folding marked it read', $('#' + id).classList.contains('new') && $('#' + id).ariaSelected === 'true');
await done();
