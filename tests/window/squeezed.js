// 1000x800
// A message pane as narrow as it goes: no button is cut or lies over another, and nothing runs out of the pane.
await packets(2);
$('#layoutBtn').click(); await click('Vertical'); $('#layoutBtn').click();
await area('Tides and Weather'); await row('Tide tables');
await until('the message', () => words('.head h2').startsWith('Tide'));
const fits = at => {
  const all = [...$$('.head__acts > button')].map(b => b.getBoundingClientRect()), edge = $('#msg').getBoundingClientRect().right;
  check(`buttons apart at ${at}`, all.every((r, n) => r.right <= edge && all.every((o, m) => m <= n || o.left >= r.right || o.top >= r.bottom)));
  check(`no button cut at ${at}`, $$('.head__acts > button').every(b => b.scrollWidth <= b.clientWidth + 1));
  check(`the facts fit at ${at}`, $$('.facts dd').every(d => d.scrollWidth <= d.clientWidth + 1 && d.getBoundingClientRect().right <= edge));
};
fits($('#msg').offsetWidth);
for (let n = 0; n < 45; n++) { $('#listEdge').focus(); press('ArrowRight'); fits($('#msg').offsetWidth); }
same('as narrow as it goes', $('#msg').offsetWidth, 280);
same('the words are still said', $('#reply').ariaLabel, 'Reply');
for (let n = 0; n < 6; n++) press('ArrowLeft');
await done();
