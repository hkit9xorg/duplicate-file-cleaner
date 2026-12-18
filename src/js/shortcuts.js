'use strict';
/* Global keyboard shortcuts. Browser only: window.DupShortcuts.
   attach({onAction}) -> detach(). onAction(action, event).
   Ignores everything while typing in input/textarea/select/contentEditable
   (the app handles its rename input itself, including Enter/Esc). */
(function (root) {
  if (!root) return;

  function isTypingTarget(target) {
    if (!target) return false;
    var tag = (target.tagName || '').toUpperCase();
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return true;
    if (target.isContentEditable) return true;
    return false;
  }

  function mapAction(e) {
    var key = e.key;
    var ctrl = e.ctrlKey || e.metaKey;
    var shift = e.shiftKey;
    var alt = e.altKey;

    if (key === 'ArrowUp' && !ctrl && !alt) return 'move-up';
    if (key === 'ArrowDown' && !ctrl && !alt) return 'move-down';
    if (ctrl && shift && (key === 'C' || key === 'c')) return 'copy-paths';
    if (ctrl && !shift && (key === 'a' || key === 'A')) return 'select-all';
    if (ctrl && !shift && (key === 'c' || key === 'C')) return 'copy';
    if (ctrl && !shift && (key === 'x' || key === 'X')) return 'cut';
    if (ctrl && !shift && (key === 'v' || key === 'V')) return 'paste';
    if (key === 'Delete' && shift) return 'delete-permanent';
    if (key === 'Delete') return 'delete';
    if (key === 'F2') return 'rename';
    if (key === 'Enter' && alt) return 'properties';
    if (key === 'Enter') return 'open';
    if (key === 'Escape') return 'escape';
    if ((key === ' ' || key === 'Spacebar') && !ctrl && !alt) return 'toggle-check';
    return null;
  }

  function attach(options) {
    var onAction = (options && options.onAction) || function () {};
    function handler(e) {
      if (isTypingTarget(e.target)) return;
      var action = mapAction(e);
      if (!action) return;
      e.preventDefault();
      onAction(action, e);
    }
    root.addEventListener('keydown', handler);
    return function detach() {
      root.removeEventListener('keydown', handler);
    };
  }

  root.DupShortcuts = { attach: attach, mapAction: mapAction };
})(typeof window !== 'undefined' ? window : null);
