// 1400x900
await packets(2);
await area('General chat');
await row('What are you all reading');
$('#layoutBtn').click(); await wait(50);
await click('Wide');
await until('laid out wide', () => $('#work').dataset.layout === 'wide');
same('the message is as wide as the window', $('#msg').offsetWidth, innerWidth);
await done();
