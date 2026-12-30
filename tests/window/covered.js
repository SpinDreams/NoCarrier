// 1100x760
// packets: GALLERY.QWK OLDMILL.QWK HARBOUR.QWK
// More areas than there is height for: what stands at the bottom covers the folders that scroll under it, and their marks.
await packets(3);
const own = $('.tree__own'), tree = $('.tree'); let under = 0;
for (tree.scrollTop = 0; ; tree.scrollTop += 7) {
  const box = own.getBoundingClientRect();
  for (const mark of $$('.tree .fold')) {
    const r = mark.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2;
    if (y > box.top + 1 && y < box.bottom - 1) { under++; check('a mark shows through', own.contains(document.elementFromPoint(x, y))); }
  }
  if (tree.scrollTop + tree.clientHeight >= tree.scrollHeight - 1) break;
}
check('some were under it', under > 0);
tree.scrollTop = 0; for (; !$$('.tree .fold').some(m => { const y = m.getBoundingClientRect().top; return y > own.getBoundingClientRect().top + 12 && y < innerHeight - 60; }) && tree.scrollTop < 400;) tree.scrollTop += 5;
await done();
