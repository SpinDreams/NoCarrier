// 1100x700
// With the message pane away, Enter opens a message over the list, and Escape goes back.
await packets(1);
await area('General chat');
press('F8'); await wait(100);
check('the message pane is away', !$('#msg').offsetParent);
$('#rows').focus(); press('Home'); await wait(80); press('Enter');
await until('the message is over the list', () => $('#msg').offsetParent && !$('#list').offsetParent && $('.head'));
press('Escape'); await wait(100);
check('back at the list', $('#list').offsetParent && !$('#msg').offsetParent);
press('F8'); await wait(200);
check('both show again', $('#list').offsetParent && $('.head')?.offsetParent);
await done();
