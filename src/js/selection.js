'use strict';
/* Selection logic for Duplicate File Cleaner.
   Works in browser (window.DupSelection) and Node (module.exports). */
(function (root, factory) {
  var api = factory();
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  if (root) root.DupSelection = api;
})(typeof window !== 'undefined' ? window : null, function () {

  function fileId(file) {
    return file.id != null && file.id !== '' ? file.id : file.path;
  }

  function createState() {
    return {
      selectedIds: new Set(),
      checkedIds: new Set(),
      anchorIndex: -1,
      focusedIndex: -1,
      cutIds: new Set()
    };
  }

  function clampIndex(index, len) {
    if (len <= 0) return -1;
    if (index < 0) return 0;
    if (index > len - 1) return len - 1;
    return index;
  }

  function selectRange(state, ids, from, to) {
    state.selectedIds.clear();
    var lo = Math.min(from, to);
    var hi = Math.max(from, to);
    for (var i = lo; i <= hi; i++) {
      if (ids[i] != null) state.selectedIds.add(ids[i]);
    }
  }

  /* opts: {ctrl, shift} */
  function click(state, ids, index, opts) {
    opts = opts || {};
    if (!ids || ids.length === 0) return state.focusedIndex;
    index = clampIndex(index, ids.length);
    if (opts.shift && state.anchorIndex >= 0 && state.anchorIndex < ids.length) {
      selectRange(state, ids, state.anchorIndex, index);
      state.focusedIndex = index;
      /* anchor giữ nguyên */
    } else if (opts.ctrl) {
      var id = ids[index];
      if (state.selectedIds.has(id)) state.selectedIds.delete(id);
      else state.selectedIds.add(id);
      state.focusedIndex = index;
      state.anchorIndex = index;
    } else {
      state.selectedIds.clear();
      state.selectedIds.add(ids[index]);
      state.focusedIndex = index;
      state.anchorIndex = index;
    }
    return state.focusedIndex;
  }

  /* opts: {shift}. Returns new focusedIndex (-1 when empty). */
  function move(state, ids, delta, opts) {
    opts = opts || {};
    if (!ids || ids.length === 0) {
      state.focusedIndex = -1;
      return -1;
    }
    var current = state.focusedIndex;
    var next;
    if (current < 0) next = delta >= 0 ? 0 : ids.length - 1;
    else next = clampIndex(current + delta, ids.length);

    if (opts.shift) {
      if (state.anchorIndex < 0 || state.anchorIndex >= ids.length) {
        state.anchorIndex = current >= 0 ? current : next;
      }
      selectRange(state, ids, state.anchorIndex, next);
      state.focusedIndex = next;
    } else {
      state.selectedIds.clear();
      state.selectedIds.add(ids[next]);
      state.focusedIndex = next;
      state.anchorIndex = next;
    }
    return state.focusedIndex;
  }

  function selectAll(state, ids) {
    state.selectedIds.clear();
    (ids || []).forEach(function (id) { state.selectedIds.add(id); });
    if (ids && ids.length > 0 && state.focusedIndex < 0) state.focusedIndex = 0;
    return state.selectedIds;
  }

  /* Giữ nguyên checkedIds và cutIds. */
  function clearSelection(state) {
    state.selectedIds.clear();
    state.anchorIndex = -1;
    state.focusedIndex = -1;
  }

  function toggleChecked(state, id) {
    if (state.checkedIds.has(id)) state.checkedIds.delete(id);
    else state.checkedIds.add(id);
    return state.checkedIds.has(id);
  }

  function setChecked(state, ids, value) {
    (ids || []).forEach(function (id) {
      if (value) state.checkedIds.add(id);
      else state.checkedIds.delete(id);
    });
    return state.checkedIds;
  }

  function keeperIndex(files, mode) {
    var best = 0;
    for (var i = 1; i < files.length; i++) {
      var f = files[i];
      var b = files[best];
      if (mode === 'keep-oldest') {
        if ((f.modified_ms || 0) < (b.modified_ms || 0)) best = i;
      } else if (mode === 'keep-newest') {
        if ((f.modified_ms || 0) > (b.modified_ms || 0)) best = i;
      } else if (mode === 'keep-shortest-path') {
        if (String(f.path || '').length < String(b.path || '').length) best = i;
      } else if (mode === 'keep-longest-path') {
        var lenF = String(f.path || '').length;
        var lenB = String(b.path || '').length;
        /* Hòa độ dài: giữ file mới nhất; hòa nữa giữ thứ tự hiện tại. */
        if (lenF > lenB ||
            (lenF === lenB && (f.modified_ms || 0) > (b.modified_ms || 0))) best = i;
      }
    }
    return best;
  }

  /*
   * autoSelect(groups, mode, sensitiveIds?) -> Set of ids to CHECK for deletion.
   * mode: 'keep-oldest' | 'keep-newest' | 'keep-shortest-path' | 'keep-longest-path' | 'none'
   * sensitiveIds (optional Set of id and/or path): files flagged sensitive are
   * NEVER ticked for deletion automatically; the user decides manually.
   */
  function autoSelect(groups, mode, sensitiveIds) {
    var result = new Set();
    if (!groups || mode === 'none' || !mode) return result;
    var sensitive = sensitiveIds || null;
    groups.forEach(function (group) {
      var files = (group && group.files) || [];
      if (files.length < 2) return;
      var keep = keeperIndex(files, mode);
      files.forEach(function (file, i) {
        if (i === keep) return;
        if (sensitive && (sensitive.has(fileId(file)) || sensitive.has(file.path))) return;
        result.add(fileId(file));
      });
    });
    return result;
  }

  /* Groups whose every file is in selectedSet (100% selected). */
  function fullySelectedGroups(groups, selectedSet) {
    if (!groups || !selectedSet) return [];
    return groups.filter(function (group) {
      var files = (group && group.files) || [];
      if (files.length === 0) return false;
      return files.every(function (file) {
        return selectedSet.has(fileId(file)) || selectedSet.has(file.path);
      });
    });
  }

  return {
    createState: createState,
    click: click,
    move: move,
    selectAll: selectAll,
    clearSelection: clearSelection,
    toggleChecked: toggleChecked,
    setChecked: setChecked,
    autoSelect: autoSelect,
    fullySelectedGroups: fullySelectedGroups,
    fileId: fileId
  };
});
