// 1400x900
// Two packets, a thread, and what stands beside a message.
await packets(2);
same('boards', $$('.tree__board .tree__name').map(e => e.innerText), ['Harbour Lights BBS', 'The Old Mill']);
await area('General chat');
await row('What are you all reading');
await until('the message shows', () => words('.head h2').startsWith('What are you all'));
await until('its answers show', () => words('.margin h3') === '2 answers');
await row('Re: What are you all reading');
await until('what it answers shows', () => words('.margin').includes('This answers'));
check('a quote is coloured', $('.letter .q1'));
await done();
