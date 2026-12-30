// 1400x900
await packets(1);
await area('General chat'); await row('Thursday chat moves');
await click('Reply'); await until('the writing pane', () => $('#write').offsetParent);
type('#text', 'Good.'); await click('Save'); await click('Save replies'); await click('OK');
await click('Yes, it is sent');
await until('the outbox is empty', () => $('#save').disabled);
await area('Sent'); await row('Thursday chat');
await until('the letter shows', () => words('.letter') === 'Good.');
await done();
