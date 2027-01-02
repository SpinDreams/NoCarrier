// 1100x900
// How much mail is kept: the question for who had NoCarrier before, and the part of Settings.
const { invoke } = window.__TAURI__.core, total = async () => (await invoke('call', { name: 'boards', args: {} })).reduce((n, b) => n + b.areas.reduce((m, a) => m + a.total, 0), 0);
const title = () => words('dialog[open] h2'), open = async () => { $('#settings').click(); await until('the settings', () => title() === 'Settings'); };
const pick = value => { const s = $('dialog[open] select[aria-label="Messages to keep"]'); s.value = value; s.dispatchEvent(new Event('change', { bubbles: true })); };
const most = 'dialog[open] input[aria-label="Most messages in each area"]', fields = () => !!$(most).offsetParent;
const kept = async () => (await invoke('call', { name: 'start', args: {} })).keeping;
await packets(3);
const all = await total();
await open();
same('a new one keeps 500', [$(most).value, $('dialog[open] select[aria-label="Messages to keep"]').value, fields()], ['500', 'limits', true]);
await click('Close'); await wait(100); check('it asked with nothing changed', !$('dialog[open]')); same('all are here', await total(), all);

// fewer: it says how many would go, and No leaves it as it was
await open(); type(most, '2'); await click('Close');
await until('how many go', () => /^Clear \d+ older messages\?$/.test(title())); const n = parseInt(title().match(/\d+/)[0], 10);
await click('Leave it as it was'); await wait(100); same('nothing went', [await total(), (await kept()).most], [all, 500]);
await open(); type(most, '2'); await click('Close'); await click('Clear them');
await until('it says so', () => words('#status') === `${n} older messages cleared`);
same('as many as it said', [await total(), await kept()], [all - n, { days: 0, keep: 'limits', most: 2 }]);

// the other ways have no numbers, and ask nothing
await open(); pick('last'); same('no numbers', fields(), false); check('what it does', words('dialog[open]').includes('takes the place of')); await click('Close'); await until('it is kept', () => !$('dialog')); await settled();
same('the last packet', [(await kept()).keep, await total()], ['last', all - n]);
await open(); pick('all'); await click('Close'); await until('it is kept', () => !$('dialog')); await settled(); same('everything', (await kept()).keep, 'all');

// who had NoCarrier before is asked once, and only when something would go
await invoke('never_asked', {});
const { askLimits } = await import('/app.js');
await askLimits(); check('it asked with nothing to clear', !$('dialog[open]')); same('still not chosen', await kept(), null);
const old = window.__TAURI__.core.invoke;
window.__TAURI__.core.invoke = (command, args) => command === 'call' && args.name === 'over' ? Promise.resolve(1234) : old(command, args);
askLimits(); await until('the question', () => title() === 'Keep the newest 500 in each area?');
check('how many', words('dialog[open]').includes('1,234 older messages')); same('the keyboard is on the safe one', document.activeElement.innerText, 'Keep everything');
await click('Keep everything'); await until('it is away', () => !$('dialog')); await settled(); same('it is kept', (await kept()).keep, 'all');
askLimits(); await wait(150); check('it asked twice', !$('dialog[open]'));
window.__TAURI__.core.invoke = old;
await open();
await done();
