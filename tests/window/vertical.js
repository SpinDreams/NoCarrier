// 1600x900
await packets(2);
await area('General chat');
await row('What are you all reading');
$('#layoutBtn').click(); await wait(50);
await click('Vertical');
$('#layoutBtn').click(); await wait(100);
check('the message is right of the list', $('#msg').getBoundingClientRect().left > $('#list').getBoundingClientRect().right - 2);
check('the list has two lines a message', $('.rows .row').offsetHeight === 51);
await done();
