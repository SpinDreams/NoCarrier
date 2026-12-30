// 1000x800
// packets: LONG.QWK
// Lines as long as their paragraphs stay inside the window, and what is quoted of them is cut to a width boards show.
await packets(1);
await area('Towpath');
await row('The towpath is closed');
await until('it opens', () => $('.letter'));
const fits = what => { const p = $('#page'), l = $('.letter'); check(`${what}: nothing beside the window (${p.scrollWidth} in ${p.clientWidth}, ${l.scrollWidth} in ${l.clientWidth})`, p.scrollWidth <= p.clientWidth && l.scrollWidth <= l.clientWidth); };
fits('as it comes');
for (const zoom of ['75', '200', '100']) { $('#zoom').value = zoom; $('#zoom').dispatchEvent(new Event('change')); await wait(50); fits(`at ${zoom}%`); }
await click('Reply');
await until('the writing pane', () => $('#write').offsetParent);
const lines = $('#text').value.split('\n'), long = lines.filter(l => l.length > 78 && !l.includes('://'));
same('quoted lines too long', long, []);
check('all of it is quoted', lines.filter(l => l.startsWith(' RQ> ')).length > 15 && lines.some(l => l.startsWith(' Ro>> ')));
type('#text', '');
$('.bit').click();
const one = $('#text').value.trimEnd().split('\n');
check('a paragraph that is clicked too', one.length > 5 && one.every(l => l.length <= 78 && l.trim().startsWith('RQ> ')));
await done();
