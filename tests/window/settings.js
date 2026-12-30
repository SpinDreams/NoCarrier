// 1100x760
await packets(1);
document.documentElement.dataset.look = 'dark';
$('#settings').click(); await until('settings', () => words('dialog').includes('Settings'));
await done();
