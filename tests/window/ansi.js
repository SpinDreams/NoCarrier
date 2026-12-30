// 1400x900
await packets(1);
await area('ANSI art');
await row('The mill at night');
await until('the picture shows', () => $('.letter.screen .solid'));
document.documentElement.dataset.look = 'dark';
same('buttons', $$('.head__acts button').map(b => b.innerText || b.ariaLabel), ['Reply', 'Private reply', 'Forward', 'Star: to come back to it (S)', 'Delete (Del)']);
same('under it', $$('.msgbar button').map(b => b.ariaLabel), ['Colour', 'Save as a text file', 'Print (Ctrl+P)']);
await done();
