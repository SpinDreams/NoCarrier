// 1280x700
// Letters kept by an older version, and replies the board no longer takes where they were going.
await packets(1);
const { invoke } = window.__TAURI__.core, writing = () => until('the writing pane', () => $('#write').offsetParent);
const areas = (await invoke('call', { name: 'boards', args: {} }))[0].areas, id = name => areas.find(a => a.name === name).id;
const kept = (subject, more) => invoke('call', { name: 'keep', args: { now: '2026-12-01 10:00', letter: { id: 0, kind: 'new', area: id('General chat'), answers: null, to: '', subject, body: 'Hello.', private: false, state: 'draft', changed: '', saved: '', ...more } } });
await kept('To one in public', { to: 'Bob', state: 'outbox' });
await kept('No name yet', { kind: 'reply', area: id('Private mail'), private: true });
await kept('Private where all is public', { kind: 'reply', to: 'Bob', private: true });
await (await import('/app.js')).refresh();
const open = async (where, subject) => { await area(where); await row(subject); await click(where === 'Outbox' ? 'Change it' : 'Carry on writing'); await writing(); };
const saved = () => until('it in the outbox', () => words('#status').startsWith('In the outbox')), facts = async subject => { await area('Outbox'); await row(subject); return words('#msg .facts'); };

await open('Outbox', 'To one in public'); same('to', words('#wToName'), 'Bob'); await click('Save'); await saved();
const one = await facts('To one in public'); check('it was changed only by being opened: ' + one, one.includes('Bob') && one.includes('1 Dec 2026, 10:00'));

await open('Drafts', 'No name yet'); type('#wTo', 'Bo'); await until('it is kept', () => words('#writeNote').startsWith('Kept')); type('#wTo', 'Bob Smith'); await click('Save'); await saved();
const two = await facts('No name yet'); check('to half a name: ' + two, two.includes('Bob Smith'));

await open('Drafts', 'Private where all'); check('nowhere to choose', $('#wArea').offsetParent && !$('#wPlace').offsetParent);
$('#wArea').value = id('Private mail'); $('#wArea').dispatchEvent(new Event('change', { bubbles: true })); same('to', words('#wToName'), 'Bob'); await click('Save'); await saved();
const three = await facts('Private where all'); check('where it went: ' + three, three.includes('Private mail') && three.includes('Bob'));
await done();
