// 1500x800
// What a message answers stands beside it, or under it when there is too little room: never more than 40%, and each part scrolls.
await packets(1); await area('General chat');
const box = q => $(q).getBoundingClientRect(), under = () => $('.spread').classList.contains('spread--under');
const open = async () => { await row('Re: What are you all reading'); await until('what it answers', () => words('.margin').includes('This answers')); };
await open();
const fits = where => {
  const page = box('#page'), side = box('.margin'), all = box('.spread');
  if (under()) {
    check(`under at ${where}`, side.top >= page.bottom - 1 && side.width >= all.width - 1 && side.bottom <= all.bottom + 1);
    check(`not over 40% at ${where}: ${side.height} of ${all.height}`, side.height > 0 && side.height <= all.height * .4 + 1);
  } else check(`beside at ${where}`, side.left >= page.right - 1 && side.width >= 240);
  check(`all can be reached at ${where}`, [$('#page'), $('.margin')].every(x => x.scrollHeight <= x.clientHeight + 1 || getComputedStyle(x).overflowY === 'auto'));
};
check('beside when wide', !under()); fits('the start');
const zoomed = async z => { $('#zoom').value = z; $('#zoom').onchange(); await wait(120); fits(`${z}%`); };
await zoomed(200); check('under at 200%', under()); await zoomed(100); check('beside again', !under());
$('#layoutBtn').click(); await click('Vertical'); $('#layoutBtn').click(); await wait(120);
let was = under(), turns = 0;
for (let n = 0; n < 40; n++) { $('#listEdge').focus(); press('ArrowRight'); await wait(30); fits($('#msg').offsetWidth); if (under() !== was) { was = under(); turns++; } }
check('under when narrow', under()); check(`it went to and fro ${turns} times`, turns <= 1);

// nothing before or after it: the page has all the room
await row('Thursday chat');
await until('the other message', () => words('.head h2').startsWith('Thursday')); await wait(150);
same('no empty part', $('.margin').offsetHeight, 0); same('the page has it all', Math.round(box('#page').height), Math.round(box('.spread').height));
await open();
await done();
