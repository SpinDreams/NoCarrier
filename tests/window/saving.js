// 1400x900
// Write, put in the outbox, save the file, say it was sent.
await packets(2);
await area('General chat');
await row('Thursday chat moves');
press('r'); await until('the writing pane', () => $('#write').offsetParent);
type('#text', $('#text').value + 'I will bring two questions. Neither is about boats.\n\nAnn');
press('Enter', { ctrlKey: true });
await until('it is in the outbox', () => words('#waiting') === '1');
await area('Private mail'); await row('That modem you were');
await click('Reply'); await until('the writing pane', () => $('#write').offsetParent);
check('an answer to private mail is private', words('#wPlace') === 'Private mail');
type('#text', 'Post it, please. I will send the postage.'); await click('Save');
await until('two wait', () => words('#waiting') === '2');
await click('Save replies');
await until('it says where the file is', () => words('dialog').includes('OLDMILL.REP'));
await said(words('dialog').replace(/\s+/g, ' ').slice(0, 90));
await click('OK');
await until('the outbox asks', () => words('#listNote').includes('Has The Old Mill got the file?'));
await row('That modem');
await done();
