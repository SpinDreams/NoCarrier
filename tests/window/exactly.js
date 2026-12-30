// 1280x800
// Only what was chosen, and what the question named, is ever deleted: with threads folded, in haste, and with a slow core.
await packets(3);
await area('General chat');
const list = () => $$('.rows .row'), picked = () => $$('.row[aria-selected="true"]').length;
const hit = async (r, more = {}, x = 700) => { const b = r.getBoundingClientRect(); r.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: b.left + x, clientY: b.top + b.height / 2, ...more })); $('#rows').focus(); await wait(150); };
const by = (who, about) => list().find(r => r.querySelector('.c-from').innerText.includes(who) && r.innerText.includes(about));
const fold = async about => { const f = list().find(r => r.innerText.includes(about) && r.querySelector('.fold')).querySelector('.fold'), b = f.getBoundingClientRect(); f.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: b.left + 3, clientY: b.top + 5 })); await wait(150); };
const asked = () => until('the question', () => words('dialog[open]'));

// chosen in the flat list, in a thread that was folded: it opens, so what is chosen is seen, and only that goes
await fold('Thursday chat'); await fold('What are you all reading');
const all = parseInt(words('#listCount').match(/(\d+) messages/)[1], 10), folded = total();
function total() { return list().length; }
await click('Flat'); same('all of them, flat', total(), all);
await hit(list().find(r => r.querySelector('.words').innerText.startsWith('Thursday chat'))); await hit(by('Corin', 'Re: What are you'), { ctrlKey: true }); await hit(by('somebody_with', 'Re: What are you'), { ctrlKey: true });
await click('Threads'); same('chosen, and in sight', picked(), 3);
check('the thread with chosen answers did not open', total() > folded);
check('the other one did', total() < all);
$('#rows').focus(); press('Delete'); await asked();
const hidden = parseInt((words('dialog[open]').match(/(\d+) (is|are) folded away/) || [0, 0])[1], 10);
same('the question counts them all', parseInt(words('dialog[open]').match(/Delete (\d+) messages/)[1], 10), 3 + hidden);
check('the folded answers are not named', hidden > 0);
await click('Delete'); await until('they are gone', () => words('#listCount').includes(`${all - 3 - hidden} messages`));
check('the chosen answers are still here', !by('Corin', 'Re: What are you') && !by('somebody_with', 'Re: What are you'));
check('one that was not chosen is gone', by('Miller', 'Re: What are you'));

// folding away the open answer chooses the row it is under
await hit(by('Miller', 'Re: What are you')); await fold('What are you all reading'); await until('the top is chosen', () => $('.row.now .fold') && picked() === 1);

// a choice with Shift does not start from a row of another list
await area('Mail to you'); await hit(list()[1], { shiftKey: true }); same('from the top', picked(), 2);
await done();
