// 1400x900
// The next packet from the same board adds only what is new, and one of its areas is long.
document.documentElement.dataset.look = 'light';
await packets(3);
same('what it says', words('#status'), 'The Old Mill opened: 403 new messages, 4 already here');
same('boards', $$('.tree__board').length, 2);
await area('Files wanted');
await until('the area shows', () => words('#listName') === 'Files wanted');
const list = $('#rows');
check('the list scrolls', list.scrollHeight === 400 * 25 && list.clientHeight < 400);
check('only the rows in sight are made', $$('.rows .row').length < 40);
list.focus(); press('End');
await until('the last one opens', () => words('.head h2') === 'File 000 of the old collection');
check('it is in sight', $('.rows .row[aria-selected="true"]').getBoundingClientRect().bottom <= list.getBoundingClientRect().bottom + 1);
press(' '); await until('space goes on to an unread one', () => words('.head h2') !== 'File 000 of the old collection');
await done();
