// 1500x700
// The size of the whole window is kept, and each message in the list has a line under it, also where a list has two lines a message.
const tauri = window.__TAURI__.core, quick = tauri.invoke, asked = [];
tauri.invoke = async (command, args) => { if (command === 'size') asked.push(args.percent); return quick(command, args); };
await packets(1); await area('General chat');
const rowsAt = () => $$('.rows .row').slice(0, 3).map(r => r.getBoundingClientRect()), apart = () => { const [a, b] = rowsAt(); return Math.round(b.top - a.top) === Math.round(a.height); };
check('no line between messages', getComputedStyle($('.rows .row')).borderBottomWidth !== '0px'); check('rows over each other', apart());
$('#settings').click(); await until('the settings', () => $('dialog[open] select')); const s = $('dialog[open] select'); same('at first', s.value, '100');
s.value = '125'; s.dispatchEvent(new Event('change', { bubbles: true })); await wait(50); same('asked for', asked, [125]);
same('kept', JSON.parse(localStorage.getItem('nocarrier')).scale, 125); s.value = '100'; s.dispatchEvent(new Event('change', { bubbles: true })); await click('Close');
$('#layoutBtn').click(); await click('Vertical'); $('#layoutMenu').hidden || press('Escape'); await wait(150);
check('two lines a message', $('.rows .row').offsetHeight > 45); check('rows over each other in two lines', apart()); await row('Re: What are you all reading'); await wait(150);
await done();
