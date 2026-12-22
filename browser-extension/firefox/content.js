/* FastManager Download Bridge — content script.
 * Intercepts clicks on magnet: links so they open directly in FastManager. */
(function () {
  "use strict";
  const EXT = globalThis.browser ?? globalThis.chrome;
  if (!EXT || !EXT.runtime || !EXT.runtime.sendMessage) return;

  function magnetFromEvent(e) {
    const path = e.composedPath ? e.composedPath() : [];
    for (const node of path) {
      if (node && node.tagName === "A" && node.href && /^magnet:/i.test(node.href)) {
        return node.href;
      }
    }
    const target = e.target && e.target.closest ? e.target.closest("a[href]") : null;
    if (target && target.href && /^magnet:/i.test(target.href)) return target.href;
    return null;
  }

  function handle(e) {
    const magnet = magnetFromEvent(e);
    if (!magnet) return;
    // Only left clicks and middle clicks are intercepted; modified clicks keep browser behaviour.
    if (e.type === "click" && (e.button !== 0 || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey)) return;
    e.preventDefault();
    e.stopPropagation();
    try {
      const maybe = EXT.runtime.sendMessage({ type: "fm-magnet", url: magnet }, () => void EXT.runtime.lastError);
      if (maybe && typeof maybe.catch === "function") maybe.catch(() => {});
    } catch (_) {
      // extension context invalidated after reload
    }
  }

  document.addEventListener("click", handle, true);
  document.addEventListener("auxclick", handle, true);
})();
