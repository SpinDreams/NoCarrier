// 1280x800
// Choosing several rows with Ctrl and Shift, and deleting them.
await packets(1);
await area('General chat');
const subjects = () => $$('.rows .row').map(r => r.querySelector('.words').innerText), picked = () => $$('.row[aria-selected="true"]').length, total = () => S().length;
const S = () => $$('.rows .row'), at = n => S()[n];
const hit = async (n, more = {}) => { const r = at(n), b = r.getBoundingClientRect(); r.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: b.left + 700, clientY: b.top + b.height / 2, ...more })); $('#rows').focus(); await wait(150); };
const all = total();
same('messages at first', all, 7);

// one, with the key: Enter says yes, and the next row is chosen
await hit(1); const second = subjects()[2];
press('Delete'); await until('the question', () => words('dialog').startsWith('Delete this message?'));
check('Delete has not got the keyboard', document.activeElement.innerText === 'Delete');
await click('Keep'); await until('the question is away', () => !$('dialog')); await wait(100); same('kept', total(), all);
press('Delete'); await until('the question', () => $('dialog[open]')); await click('Delete'); await until('one less', () => total() === all - 1);
same('the next one is chosen', $('.row[aria-selected="true"] .words').innerText, second);
same('the keyboard after it', document.activeElement.id, 'rows');

// several
await hit(0); await hit(2, { ctrlKey: true }); same('two with Ctrl', picked(), 2);
same('the pane says so', words('#msg h2'), '2 messages chosen');
same('and the list', words('#listCount'), `2 of ${all - 1} chosen`);
await hit(2, { ctrlKey: true }); same('back to one', picked(), 1); check('it is not open', $('.head h2'));
await hit(3, { shiftKey: true }); same('four with Shift', picked(), 4);
await hit(1, { shiftKey: true }); same('two, from the same start', picked(), 2);
press('ArrowDown', { shiftKey: true }); await wait(100); same('three with Shift and an arrow', picked(), 3);
press('r'); press('f'); await wait(100); check('several can be answered', !$('#write').offsetParent);
press('Escape'); await until('one again', () => picked() === 1);
press('a', { ctrlKey: true }); await wait(100); same('all of them', picked(), all - 1);
press('u'); await until('all read', () => !named('Mark all read') && named('Mark as unread')); press('u'); await until('none read', () => $$('.row.new').length === all - 1);
press('ArrowDown'); await until('an arrow goes back to one', () => picked() === 1);

// a folded thread goes whole, and the question says so
const top = $$('.rows .row').findIndex(r => r.querySelector('.fold')); await hit(top); const thread = words('.row.now .words');
press('ArrowLeft'); await wait(100);
const hidden = parseInt($('.row.now .more').innerText, 10);
press('Delete'); await until('the question', () => words('dialog').startsWith(`Delete ${hidden + 1} messages?`));
check('it does not say what is folded', words('dialog').includes('folded away'));
await click('Delete'); await until('the thread is gone', () => !subjects().includes(thread));
const left = total(); same('what is left', left, all - 1 - hidden - 1);

// they do not come back with the next packet, which has some of the same ones
await packets(2); await area('General chat');
check('the thread came back', !subjects().includes(thread));

// not from the boards
const rows = total(); await hit(0); $$('.tree__item')[3].focus(); press('Delete'); await wait(100); check('Del in the boards asked', !$('dialog[open]'));

// letters too
await area('General chat'); same('all still here', total(), rows);
for (const text of ['One.', 'Two.']) { await hit(0); press('r'); await until('the writing pane', () => $('#write').offsetParent); type('#text', text); press('Enter', { ctrlKey: true }); await until('the list', () => !$('#write').offsetParent); await wait(150); }
await area('Outbox'); same('two wait', total(), 2);
press('a', { ctrlKey: true }); await wait(100); press('Delete'); await until('the question', () => words('dialog').startsWith('Delete 2 letters?'));
check('it does not say they are unsent', words('dialog').includes('not been sent'));
await click('Delete'); await until('none', () => words('.rows__none').startsWith('Nothing is waiting'));

// a picture for the eye
await area('ANSI art'); press('a', { ctrlKey: true }); await wait(100); $('#rows').focus(); press('Delete'); await wait(100);
await done();
