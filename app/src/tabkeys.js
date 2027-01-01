// Left and Right along a row of tabs (Details, Settings, Emulator Settings,
// Saves, the manual reader), as tabs work everywhere: the next one is
// picked and takes the focus, round the ends. Tab still leaves the row.

/** The tab `by` places after `tab` among `tabs` (round the ends), or null when there is no other. */
export function tabAfter(tabs, tab, by) {
  const i = tabs.indexOf(tab);
  if (i < 0 || tabs.length < 2) return null;
  return tabs[(i + by + tabs.length) % tabs.length];
}

export function arrowsTurnTabs() {
  document.addEventListener("keydown", (e) => {
    const by = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    const tab = e.target?.closest?.('[role="tab"]');
    if (!by || !tab || e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
    const next = tabAfter([...(tab.closest('[role="tablist"]')?.querySelectorAll('[role="tab"]:not(:disabled)') ?? [])], tab, by);
    if (!next) return;
    e.preventDefault();
    next.focus();
    next.click();
  });
}
