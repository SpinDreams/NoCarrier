// Two boards with replies waiting: each has its own file, and a letter does not wander from one to the other.
await packets(2);
const send = async (where, subject) => {
  await area(where);
  await click('New message');
  await until('the writing pane', () => $('#write').offsetParent);
  type('#wSubject', subject);
  type('#text', 'Hello.');
  await click('Save');
  await until('it in the outbox', () => words('#status').startsWith('In the outbox'));
};
await send('Main Board', 'To the harbour');
await send('General chat', 'To the mill');
for (const [name, code] of [['Harbour Lights BBS', 'HARBOUR'], ['The Old Mill', 'OLDMILL']]) {
  await click('Save replies');
  await click(name);
  await until('the file', () => words('dialog[open]').includes(code + '.REP'));
  await click('OK');
}
const lines = $$('.note__one');
same('boards with a file', lines.length, 2);
for (const line of lines) [...line.querySelectorAll('button')].at(-1).click();         // says which file is shown: HARBOUR, then OLDMILL
await settled();
await area('General chat');
await click('New message');
await until('the writing pane', () => $('#write').offsetParent);
same('To at first', [words('#wToName'), !!$('#wTo').offsetParent], ['All', false]);
const choose = text => { const o = [...$('#wArea').options].find(o => o.text.endsWith(text)); $('#wArea').value = o.value; $('#wArea').dispatchEvent(new Event('change', { bubbles: true })); };
choose('Private mail');
same('To in private mail', [$('#wTo').value, !!$('#wTo').offsetParent, !!$('#wToName').offsetParent], ['', true, false]);
type('#wTo', 'Skipper');
check('private mail has its padlock', $('#wArea').selectedOptions[0].text !== 'Private mail');
choose('General chat');
same('To in public again', [words('#wToName'), !!$('#wTo').offsetParent], ['All', false]);
check('a tick where the area decides', !$('#wPrivate').offsetParent);
await done();
