// Light or dark, the size and the panes, before the page is drawn, so it never flashes. "auto" follows the computer.
(function () {
  const root = document.documentElement;
  let kept = {};
  try { kept = JSON.parse(localStorage.getItem('nocarrier') || '{}'); } catch (_) { /* start afresh */ }
  if (kept.look === 'light' || kept.look === 'dark') root.dataset.look = kept.look;
  window.__TAURI__.core.invoke('size', { percent: kept.scale || 100 });
  for (const [name, value] of [['--tree-w', kept.treeW], ['--list-h', kept.listH], ['--list-w', kept.listW]])
    if (value) root.style.setProperty(name, value + 'px');
})();
