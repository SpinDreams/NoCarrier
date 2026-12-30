// 1400x900
// The lines between panes: dragged, moved with the keys, put back, and kept.
await packets(1);
const tree = $('#tree'), list = $('#list'), mouse = (bar, type, x, y) => bar.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerId: 1, clientX: x, clientY: y }));
for (const bar of [$('#treeEdge'), $('#listEdge')]) bar.setPointerCapture = () => {};
const wide = tree.offsetWidth, high = list.offsetHeight;
mouse($('#treeEdge'), 'pointerdown', 236, 400); mouse($('#treeEdge'), 'pointermove', 300, 400); mouse($('#treeEdge'), 'pointerup', 300, 400);
same('the boards are wider', tree.offsetWidth, wide + 64);
mouse($('#treeEdge'), 'pointermove', 500, 400);
same('and stay so once let go', tree.offsetWidth, wide + 64);
$('#listEdge').focus(); press('ArrowDown'); press('ArrowDown');
same('the list is higher', list.offsetHeight, high + 32);
mouse($('#listEdge'), 'pointerdown', 700, 400); mouse($('#listEdge'), 'pointermove', 700, 5000); mouse($('#listEdge'), 'pointerup', 700, 5000);
check('some of the message is always left', $('#msg').offsetHeight >= 130);
$('#treeEdge').dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
same('put back', tree.offsetWidth, wide);
check('it is kept', JSON.parse(localStorage.nocarrier).listH > 500 && JSON.parse(localStorage.nocarrier).treeW === 0);
press('b', { ctrlKey: true }); await wait(50);
same('the boards are put away', tree.offsetParent, null);
press('b', { ctrlKey: true }); await wait(50);
$('#listEdge').dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
await done();