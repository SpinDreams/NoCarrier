// 1280x800
// Many stars go as one, and a list asked for while a change is still being kept waits for it.
await packets(3);
const tauri = window.__TAURI__.core, quick = tauri.invoke; let held = '';
tauri.invoke = async (command, args) => { if (args?.name && args.name === held) await wait(400); return quick(command, args); };
await area('Files wanted'); press('a', { ctrlKey: true }); await wait(100); held = 'star'; press('s'); await area('Starred');
await until('all have a star', () => words('#listCount').includes('400 messages'));
held = ''; await area('General chat'); $('#rows').focus(); press('a', { ctrlKey: true }); await wait(100); held = 'mark'; press('u'); await area('Door games'); await area('General chat');
await until('all are read', () => words('#listName') === 'General chat' && $$('.rows .row').length > 5 && !$('.rows .row.new'));
await done();
