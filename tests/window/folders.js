// 1300x800
// packets: GALLERY.QWK
// A board that sends its tree: folders that fold, in its own order, and links to its web site.
const tauri = window.__TAURI__.core, quick = tauri.invoke, went = [];
tauri.invoke = async (command, args) => { if (command === 'open_address') went.push(args.address); return quick(command, args); };
await packets(1);
const tree = () => $$('.tree__special ~ .tree__item, .tree__folder').map(e => `${e.style.getPropertyValue('--deep')} ${e.innerText.trim().replace(/\s+/g, ' ')}`);
const whole = ['0 Front door 1', '0 Chat 1', '1 Corner 1', '0 Makers', '1 Caf\u00e9 walls', '2 Prints 1', '0 Networks', '1 AMIGA 2', '0 Old', '1 Networks', '2 AMIGA 1'];
same('the tree', tree(), whole);
same('special folders, though empty', $$('.tree__special .tree__item').map(e => e.innerText.trim()), ['Notifications', 'Private mail']);
same('empty areas', words('.tree__all'), '2 empty areas');
const folder = name => $$('.tree__folder').find(f => f.innerText.trim().startsWith(name)), inTree = name => tree().some(t => t.includes(name));
folder('Networks').querySelector('.tree__item').click(); await until('it to fold', () => !tree().includes('1 AMIGA 2'));                   // no area: its name folds it
check('folded away', tree().includes('0 Networks 2')); same('the list stays', words('#listName'), 'Front door');
folder('Chat').querySelector('.fold').click(); await until('an area to fold too, by its mark', () => !inTree('Corner')); check('with what is in it', tree().includes('0 Chat 2'));
folder('Chat').querySelector('.tree__item').click(); await until('the area that is a folder', () => words('#listName') === 'Chat'); check('it stays folded', !inTree('Corner'));
same('kept', JSON.parse(localStorage.getItem('nocarrier')).folded.length, 2);
await row('Who has the key'); await click('Next unread'); await until('the next one down', () => words('.head h2') === 'Quiet in here'); await until('its folder to open', () => inTree('Corner'));
await click('Next unread'); await until('then the makers', () => words('.head h2') === 'Prints of the harbour'); check('no link where the board gave none', !$('.facts .address'));
await click('Next unread'); await until('then the network', () => words('#listName') === 'Networks / AMIGA'); await until('its message', () => $('.facts .address'));
$('.facts .address').click(); $('[title="Open this message on gallery.example"]').click(); await until('both to open', () => went.length === 2);
same('opened', [went[0], /^https:\/\/gallery\.example\/message\/40[23]$/.test(went[1])], ['https://gallery.example/messages/networks/amiga', true]);
await click('2 empty areas'); await until('all of them', () => inTree('Pottery') && inTree('Empty one'));
await click('New message'); await until('the writing pane', () => $('#write').offsetParent);
check('where each is, to choose from', [...$('#wArea').options].some(o => o.text === 'Old / Networks / AMIGA') && [...$('#wArea').options].some(o => o.text === 'Makers / Pottery')); check('a folder that is no area takes no post', ![...$('#wArea').options].some(o => ['Makers', 'Networks', 'Old', 'Old / Networks'].includes(o.text))); await click('Discard');
await done();
