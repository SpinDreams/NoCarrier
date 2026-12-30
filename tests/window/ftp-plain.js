// 900x640
// A board by FTP with no protection, which may be one that is here already, and one read by hand.
// packets: OLDMILL.QWK
const board = args => window.__TAURI__.core.invoke('ftp_is', args), open = () => words('dialog[open] h2');
const go = async () => { await click('FTP'); $$('#way-ftp input').forEach((line, n) => { line.focus(); line.value = ['canal.example', '', 'Ann Example', ' a made-up passw\u00f6rd '][n]; }); press('Enter'); };
await board({ plain: true });
await click('Connect a board'); await go();
await until('the warning', () => open() === 'No protection at canal.example');
await click('Cancel');
same('and nothing is connected', [open(), $$('.tree__cog').length], ['', 0]);
await click('Connect a board'); await go(); await until('the warning', () => open() === 'No protection at canal.example');
await click('Go on without');
await until('it is connected', () => open() === 'canal.example is connected'); await click('Get and Send');
await until('its mail', () => words('#status') === 'The Canal Basin: 1 new message');
$('.tree__cog').click(); await until('the cog', () => $('dialog[open] .about'));
check('it says it is not protected', words('dialog[open]').includes('canal.example, by FTP, not protected'));
await click('Disconnect'); await click('Disconnect'); await until('it is off', () => words('#status') === 'The Canal Basin is disconnected');
// it is not called at the start, on a network that may be somebody else's
await board({}); await click('Connect a board'); await go();
await until('it is connected', () => open() === 'The Canal Basin is connected'); await click('Later');
await click('Connect a board'); await click('By hand'); await click('Open packet');
await until('the packet', () => words('#status').includes('The Old Mill opened'));
await board({ plain: true }); await click('Connect a board'); await go(); await until('the warning', () => open() === 'No protection at canal.example');
await done();