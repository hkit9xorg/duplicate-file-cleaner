'use strict';
/* Virtual list helpers. Browser: window.DupVirtualList. Node: module.exports. */
(function (root, factory) {
  var api = factory();
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  if (root) root.DupVirtualList = api;
})(typeof window !== 'undefined' ? window : null, function () {

  /*
   * computeRange({scrollTop, viewportHeight, rowHeight, total, overscan})
   * -> {start, end, offsetTop, totalHeight}; end is exclusive.
   */
  function computeRange(opts) {
    opts = opts || {};
    var total = Math.max(0, Math.floor(opts.total || 0));
    var rowHeight = opts.rowHeight > 0 ? opts.rowHeight : 34;
    var viewportHeight = Math.max(0, opts.viewportHeight || 0);
    var overscan = Math.max(0, Math.floor(opts.overscan || 0));
    var scrollTop = Math.max(0, opts.scrollTop || 0);
    var totalHeight = total * rowHeight;
    if (total === 0) return { start: 0, end: 0, offsetTop: 0, totalHeight: 0 };

    /* Clamp scrollTop so a stale scroll position past the end still
       renders the last page instead of an empty range. */
    var maxScroll = Math.max(0, totalHeight - viewportHeight);
    if (scrollTop > maxScroll) scrollTop = maxScroll;

    var start = Math.floor(scrollTop / rowHeight) - overscan;
    var end = Math.ceil((scrollTop + viewportHeight) / rowHeight) + overscan;
    if (start < 0) start = 0;
    if (start > total) start = total;
    if (end < start) end = start;
    if (end > total) end = total;
    return { start: start, end: end, offsetTop: start * rowHeight, totalHeight: totalHeight };
  }

  function fileId(file) {
    return file.id != null && file.id !== '' ? file.id : file.path;
  }

  /*
   * flattenGroups(groups) -> rows:
   *   {type:'group', group, groupIndex}
   *   {type:'file', group, groupIndex, file, fileIndex}
   * fileIndex increases across the whole list (selection index space).
   */
  function flattenGroups(groups) {
    var rows = [];
    var fileIndex = 0;
    (groups || []).forEach(function (group, groupIndex) {
      rows.push({ type: 'group', group: group, groupIndex: groupIndex });
      ((group && group.files) || []).forEach(function (file) {
        rows.push({
          type: 'file',
          group: group,
          groupIndex: groupIndex,
          file: file,
          fileIndex: fileIndex++
        });
      });
    });
    return rows;
  }

  /* File ids in fileIndex order. */
  function fileIdsOf(groups) {
    var ids = [];
    (groups || []).forEach(function (group) {
      ((group && group.files) || []).forEach(function (file) {
        ids.push(fileId(file));
      });
    });
    return ids;
  }

  return {
    computeRange: computeRange,
    flattenGroups: flattenGroups,
    fileIdsOf: fileIdsOf
  };
});
