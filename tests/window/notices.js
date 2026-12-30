// 1280x800
// A board's notifications can be deleted, one or many, and stay away when the next packet has the same ones.
await packets(1); await area('Notifications');
const names = () => $$('.rows .row .words').map(x => x.innerText);
same('at first', names(), ['Welcome', 'News', 'House rules', 'New files']);
await row('News'); await until('it is open', () => words('.head h2') === 'News');
$('.head__acts .iconbtn').click(); await until('the question', () => words('dialog[open]').startsWith('Delete this notification?'));
check('when it comes back', words('dialog[open]').includes('only when the board changes it')); await click('Delete');
await until('one less', () => names().length === 3); same('it says so', words('#status'), 'Deleted 1 notification');
$('#rows').focus(); press('s'); press('u'); await wait(100); check('a star on a notification', !$('.rows .starred'));
press('a', { ctrlKey: true }); await until('all are chosen', () => words('#msg h2') === '3 notifications chosen');
same('what can be done with them', $$('#msg .head__acts button').map(b => b.innerText.trim()), ['Delete']);
await click('Delete'); await until('the question', () => words('dialog[open]').startsWith('Delete 3 notifications?')); await click('Delete');
await until('none', () => words('.rows__none') === 'Empty');
await packets(2);
same('the folders stay, and they did not come back', $$('.tree__item').filter(x => x.innerText.includes('Notifications')).map(b => !!b.querySelector('.count')), [false, false]);
await done();
