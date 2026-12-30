// Taking the last board away while a letter to it is open, and what is left then.
await packets(1);
await area('General chat');
await row('Thursday chat moves');
await click('Reply');
await until('the writing pane', () => $('#write').offsetParent);
type('#text', 'Nobody will read this.');
$('.tree__cog').click();
await click('Remove from this computer');
await click('Remove it');
await until('the first screen', () => !$('#start').hidden && $('#start').offsetParent);
await wait(300);
check('the window failed', !$('.guru'));
check('Reply is there with nothing to answer', !$('#reply')?.offsetParent && $('#next').disabled && $('#new').disabled);
await done();
