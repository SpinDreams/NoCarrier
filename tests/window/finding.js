// 1100x700
await packets(2);
type('#find', 'lighthouse');
await until('found', () => words('#listName') === 'Found');
same('how many', $$('.rows .row').length, 2);
type('#find', 'tide'); await until('others found', () => $$('.rows .row').some(r => r.innerText.includes('Tide tables')));
press('Enter'); await until('the first opens', () => $('.head'));
await until('the word is lit', () => words('#page mark').toLowerCase() === 'tide' || $$('.c-subj').some(s => /tide/i.test(s.innerText)));
await done();
