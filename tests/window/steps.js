// What the window's trial scripts are written with. tools/trial.ps1 puts this in front of each.
const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)];
const said = text => window.__TAURI__.core.invoke('said', { text: String(text) });
const wait = ms => new Promise(r => setTimeout(r, ms));
/** Waits until something is so. If it never is, says so and goes no further. */
async function until(what, so) {
  for (let n = 0; n < 60; n++) { let v; try { v = so(); } catch (_) { v = false; } if (v) return v; await settled(); await wait(50); }
  await said('WRONG: never ' + what);
  await new Promise(() => {});
}
/** Asks the core something, which stops Chrome's sped-up clock until the page has caught up. */
const settled = () => window.__TAURI__.core.invoke('call', { name: 'start', args: {} });
const check = (what, so) => so || said('WRONG: ' + what);
const same = (what, is, wanted) => JSON.stringify(is) === JSON.stringify(wanted) || said(`WRONG: ${what} is ${JSON.stringify(is)} and not ${JSON.stringify(wanted)}`);
const words = s => ($(s)?.innerText || '').trim();
const press = (key, more = {}) => (document.activeElement || document.body).dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...more }));
const type = (s, text) => { const e = $(s); e.focus(); e.value = text; e.dispatchEvent(new InputEvent('input', { bubbles: true })); };
/** The button with these words on it, in the front question if there is one. */
function named(text) {
  const all = [...($('dialog[open]') || document).querySelectorAll('button')].filter(b => b.offsetParent);
  return all.find(b => b.innerText.trim() === text) || all.find(b => b.innerText.trim().startsWith(text));
}
const click = async text => { const b = await until(`a button "${text}"`, () => named(text)); b?.click(); await wait(60); };
/** A click on the row with these words, as the mouse gives it. */
async function row(text) {
  const r = await until(`a row "${text}"`, () => $$('.rows .row').find(x => x.innerText.includes(text)));
  if (!r) return;
  const at = r.getBoundingClientRect();
  r.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: at.left + 200, clientY: at.top + at.height / 2 }));
  await wait(150);
}
const area = async text => { (await until(`an area "${text}"`, () => $$('.tree__item').find(x => x.innerText.trim().startsWith(text))))?.click(); await wait(150); };
async function packets(n) {
  for (let i = 0; i < n; i++) { const was = words('#status'); await click('Open packet'); await until('a packet opened', () => words('#status') !== was); await wait(150); }
}
const done = () => said('done');
await until('the window started', () => words('#status'));
await wait(200);
