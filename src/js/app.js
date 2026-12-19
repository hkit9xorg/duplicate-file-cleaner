'use strict';
/* Duplicate File Cleaner — frontend (Tauri v2, vanilla JS, offline).
   Ngoài Tauri: chế độ demo dữ liệu mẫu. Trong Tauri: chỉ dữ liệu thật qua IPC. */
(function () {
  var Sel = window.DupSelection;
  var VL = window.DupVirtualList;
  var Fmt = window.DupFormat;
  var Tools = window.DupTools;

  var T = window.__TAURI__ || null;
  var isTauri = !!T;
  var invoke = isTauri ? T.core.invoke : null;
  var listen = isTauri ? T.event.listen : null;
  var convertFileSrc = isTauri ? T.core.convertFileSrc : null;

  var ROW_H = 34;
  var OVERSCAN = 8;

  function $(id) { return document.getElementById(id); }
  var els = {};
  ['demoBanner', 'btnAddFolder', 'includeChips', 'includeEmpty', 'btnExclude', 'excludeChips',
   'minSize', 'minUnit', 'maxSize', 'maxUnit', 'fileType', 'skipHidden', 'skipSystem',
   'useCache', 'threadCount', 'excludeExt', 'skipLibraryDirs', 'excludeDirNames',
   'btnResetExcludeDirs', 'btnScanLibrary', 'btnScanDisk', 'diskLargeMb',
   'diskOldMonths', 'diskFilter', 'btnExportCsv', 'btnExportHtml',
   'similarThreshold', 'btnScanSimilar', 'compareDirA', 'compareDirB',
   'btnPickCompareA', 'btnPickCompareB', 'btnCompare', 'compareFilter',
   'btnSaveSession', 'btnOpenSession', 'recentDirs', 'profileSelect',
   'profileName', 'btnProfileApply', 'btnProfileSave', 'btnProfileDelete',
   'btnToggleConfig', 'btnAdvanced', 'commonConfig', 'advancedPanel',
   'sensEnabled', 'sensPassword', 'sensEmail', 'sensPhone', 'sensApiKey',
   'sensPrivateKey', 'sensDb', 'sensJwt',
   'sensMaxMb', 'btnScan', 'btnScanSensitive', 'btnPause', 'btnCancel', 'btnDemo50k',
   'progressBar', 'scanStatus', 'scanStats', 'scanPath', 'tabDup', 'tabSensitive', 'tabLibrary', 'tabDisk',
   'tabSimilar', 'tabCompare', 'btnHardlink',
   'onlySensitive', 'onlySensitiveWrap',
   'autoMode', 'btnAuto', 'autoNote', 'btnExportSelectedCsv',
   'btnExportSelectedTxt', 'btnDelete', 'btnPreviewToggle', 'btnTheme',
   'viewport', 'spacer', 'rows', 'emptyState', 'preview', 'previewName', 'previewBody',
   'btnOpen', 'btnReveal', 'btnPreviewDelete', 'statusBar', 'contextMenu',
   'modalOverlay', 'deleteModal', 'modalTitle', 'modalBody', 'modalConfirmWrap',
   'modalConfirmCheck', 'modalConfirmText', 'btnModalCancel', 'btnModalDelete', 'toasts',
   'confirmOverlay', 'confirmTitle', 'confirmBody', 'btnConfirmCancel', 'btnConfirmOk'
  ].forEach(function (id) { els[id] = $(id); });

  /* ================= State ================= */
  var includeDirs = [];
  var excludeDirs = [];
  var groups = [];              // nhóm file trùng
  var findings = [];            // file nhạy cảm
  var findingsByPath = new Map();
  var view = 'dup';             // 'dup' | 'sensitive' | 'library'
  var dupState = Sel.createState();
  var sensState = Sel.createState();
  var libState = Sel.createState();
  var libraryEntries = [];      // thư mục thư viện/build + dung lượng
  var diskState = Sel.createState();
  var diskEntries = [];         // file lớn/cũ/0 byte/thư mục rỗng/shortcut hỏng
  var similarState = Sel.createState();
  var similarGroups = [];       // nhóm ảnh gần giống (dHash)
  var compareState = Sel.createState();
  var compareEntries = [];      // kết quả so sánh A/B
  var rows = [];
  var fileIds = [];             // theo fileIndex của view hiện tại
  var rowIndexByFileIndex = [];
  var allFilesById = new Map(); // id -> file (mọi nhóm / mọi finding)
  var skippedCount = 0;
  var scanning = null;          // null | 'dup' | 'sensitive'
  var paused = false;
  var previewVisible = true;
  var renamingId = null;
  var renameFocusPending = false;
  var pendingDelete = null;     // {ids, paths, permanent}
  var lastCutPaths = [];
  var demoClipboard = null;     // {paths, isCut}
  var demoTimer = null;
  var demoStep = 0;
  var demoFolderIdx = 0;
  var previewToken = 0;
  var renderScheduled = false;

  function state() {
    if (view === 'sensitive') return sensState;
    if (view === 'library') return libState;
    if (view === 'disk') return diskState;
    if (view === 'similar') return similarState;
    if (view === 'compare') return compareState;
    return dupState;
  }
  function allStates() {
    return [dupState, sensState, libState, diskState, similarState, compareState];
  }

  /* ================= Helpers ================= */
  function esc(s) {
    return String(s == null ? '' : s)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;').replace(/'/g, '&#39;');
  }
  function fmtBytes(n) {
    n = Number(n) || 0;
    if (n < 1024) return n + ' B';
    var units = ['KB', 'MB', 'GB', 'TB'];
    var v = n;
    for (var i = 0; i < units.length; i++) {
      v = v / 1024;
      if (v < 1024 || i === units.length - 1) {
        return v.toFixed(v >= 100 ? 0 : v >= 10 ? 1 : 2).replace('.', ',') + ' ' + units[i];
      }
    }
    return n + ' B';
  }
  function fmtDate(ms) {
    if (!ms) return '—';
    var d = new Date(ms);
    if (isNaN(d.getTime())) return '—';
    return d.toLocaleString('vi-VN', {
      day: '2-digit', month: '2-digit', year: 'numeric',
      hour: '2-digit', minute: '2-digit'
    });
  }
  function fmtDuration(ms) {
    if (ms == null) return '';
    if (ms < 1000) return ms + ' ms';
    return (ms / 1000).toFixed(1).replace('.', ',') + ' giây';
  }
  function displayPath(path) { return Fmt.displayPath(path); }
  function fmtNum(n) { return Fmt.formatCount(n); }
  function extOf(file) {
    var e = (file && file.extension) || '';
    if (!e && file && file.name) {
      var i = file.name.lastIndexOf('.');
      if (i > 0) e = file.name.slice(i + 1);
    }
    return String(e).replace(/^\./, '').toLowerCase();
  }
  var EXT_CATS = {
    image: ['jpg', 'jpeg', 'png', 'gif', 'bmp', 'webp', 'tif', 'tiff', 'heic', 'svg', 'ico'],
    video: ['mp4', 'mkv', 'avi', 'mov', 'wmv', 'flv', 'webm', 'm4v', 'mpg', 'mpeg'],
    doc: ['doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx', 'pdf', 'txt', 'md', 'csv', 'rtf', 'odt', 'ods', 'odp'],
    archive: ['zip', 'rar', '7z', 'tar', 'gz', 'bz2', 'xz', 'iso'],
    media: ['jpg', 'jpeg', 'png', 'gif', 'bmp', 'webp', 'tif', 'tiff', 'heic',
      'mp4', 'mkv', 'avi', 'mov', 'wmv', 'flv', 'webm', 'm4v', 'mpg', 'mpeg'],
    code: ['js', 'ts', 'tsx', 'jsx', 'py', 'php', 'java', 'cs', 'cpp', 'c', 'h',
      'rs', 'go', 'rb', 'html', 'css', 'json', 'xml', 'yml', 'yaml', 'toml',
      'sql', 'sh', 'bat', 'ps1', 'vue', 'kt', 'swift']
  };
  function extCategory(ext) {
    for (var cat in EXT_CATS) if (EXT_CATS[cat].indexOf(ext) >= 0) return cat;
    if (['txt', 'md', 'log', 'json', 'xml', 'ini', 'cfg', 'env'].indexOf(ext) >= 0) return 'text';
    return '';
  }
  function parentOf(path) {
    var i = Math.max(String(path).lastIndexOf('\\'), String(path).lastIndexOf('/'));
    return i >= 0 ? String(path).slice(0, i) : '';
  }
  function nameOf(path) {
    var i = Math.max(String(path).lastIndexOf('\\'), String(path).lastIndexOf('/'));
    return i >= 0 ? String(path).slice(i + 1) : String(path);
  }
  function joinPath(dir, name) {
    if (!dir) return name;
    var sep = dir.indexOf('\\') >= 0 ? '\\' : '/';
    return dir.replace(/[\\/]+$/, '') + sep + name;
  }
  /* Che giá trị nhạy cảm (demo + lớp bảo vệ thêm khi preview file nhạy cảm). */
  function maskText(text) {
    return String(text == null ? '' : text)
      .replace(/([A-Za-z0-9._%+-])[A-Za-z0-9._%+-]*@([A-Za-z0-9.-]+\.[A-Za-z]{2,})/g, '$1***@$2')
      .replace(/(password|passwd|pwd|mật khẩu|mat khau)(\s*[:=]\s*)\S+/gi, '$1$2••••')
      .replace(/\b(0\d)\d{6,8}(\d{2})\b/g, '$1••••••$2');
  }
  function toast(msg, isError) {
    var div = document.createElement('div');
    div.className = 'toast' + (isError ? ' error' : '');
    div.textContent = msg;
    els.toasts.appendChild(div);
    setTimeout(function () { div.remove(); }, isError ? 7000 : 4200);
  }
  function demoToast(msg) { toast('[Demo] ' + msg); }

  function normalizeFile(f) {
    f = f || {};
    if (!f.name && f.path) f.name = nameOf(f.path);
    if (!f.parent_dir && f.path) f.parent_dir = parentOf(f.path);
    if (!f.extension) f.extension = extOf(f);
    if (f.id == null || f.id === '') f.id = f.path;
    return f;
  }
  function normalizeGroup(g) {
    g = g || {};
    g.files = (g.files || []).map(normalizeFile);
    if (g.size == null && g.files.length) g.size = g.files[0].size;
    if (g.reclaimable_bytes == null) {
      g.reclaimable_bytes = (g.size || 0) * Math.max(0, g.files.length - 1);
    }
    return g;
  }
  function normalizeSimilarGroup(g) {
    g = g || {};
    g._kind = 'similar';
    g.files = (g.files || []).map(normalizeFile);
    if (g.reclaimable_bytes == null) {
      var total = g.files.reduce(function (n, f) { return n + (Number(f.size) || 0); }, 0);
      var largest = g.files.reduce(function (n, f) {
        return Math.max(n, Number(f.size) || 0);
      }, 0);
      g.reclaimable_bytes = Math.max(0, total - largest);
    }
    return g;
  }
  function normalizeFinding(f) {
    f = normalizeFile(f);
    f.counts = f.counts || {};
    ['password', 'email', 'phone', 'api_key', 'private_key',
      'db_connection', 'jwt'].forEach(function (key) {
      if (f.counts[key] == null) f.counts[key] = 0;
    });
    f.masked_hints = f.masked_hints || [];
    return f;
  }
  function rebuildFindingsIndex() {
    findingsByPath = new Map();
    findings.forEach(function (f) { findingsByPath.set(f.path, f); });
  }
  function sensitiveIdPathSet() {
    var s = new Set();
    findings.forEach(function (f) { s.add(f.id); s.add(f.path); });
    return s;
  }
  function sensitiveBadgeHtml(finding) {
    if (!finding) return '';
    var c = finding.counts || {};
    var parts = [];
    if (c.password) parts.push('Mật khẩu×' + fmtNum(c.password));
    if (c.email) parts.push('Email×' + fmtNum(c.email));
    if (c.phone) parts.push('SĐT×' + fmtNum(c.phone));
    if (c.api_key) parts.push('API key/token×' + fmtNum(c.api_key));
    if (c.private_key) parts.push('Private key×' + fmtNum(c.private_key));
    if (c.db_connection) parts.push('Kết nối DB×' + fmtNum(c.db_connection));
    if (c.jwt) parts.push('JWT×' + fmtNum(c.jwt));
    if (finding.filename_flag) parts.push('Tên file nhạy cảm');
    if (!parts.length) parts.push('Nhạy cảm');
    var html = '<span class="tag sensitive" title="File nhạy cảm — xem gợi ý đã che ở panel preview">⚠ ' +
      esc(parts.join(' · ')) + '</span>';
    if (finding.git_status) {
      html += '<span class="tag ' + Tools.gitStatusClass(finding.git_status) + '"' +
        (finding.git_root
          ? ' title="Repo: ' + esc(displayPath(finding.git_root)) + '"' : '') +
        '>' + esc(Tools.gitStatusLabel(finding.git_status)) + '</span>';
    }
    return html;
  }
  var DISK_KIND_LABELS = {
    large: 'File lớn', old: 'File cũ', zero: '0 byte',
    empty_dir: 'Thư mục rỗng', broken_link: 'Shortcut hỏng'
  };
  function diskTagHtml(entry) {
    var html = (entry.kinds || [entry.kind]).map(function (kind) {
      return '<span class="tag disk-' + kind + '">' +
        esc(DISK_KIND_LABELS[kind] || kind) + '</span>';
    }).join('');
    if (entry.detail) {
      html += '<span class="tag" title="Đích không tồn tại: ' +
        esc(displayPath(entry.detail)) + '">→ ' +
        esc(Fmt.shortenPathMiddle(entry.detail, 42)) + '</span>';
    }
    return html;
  }
  function displayedDiskEntries() {
    var filter = els.diskFilter.value;
    if (filter === 'all') return diskEntries;
    return diskEntries.filter(function (e) {
      return (e.kinds || [e.kind]).indexOf(filter) >= 0;
    });
  }
  function libraryTagHtml(entry) {
    return '<span class="tag library">' + esc(entry.kind || entry.name) + '</span>' +
      '<span class="tag">' + fmtNum(entry.file_count || 0) + ' file</span>' +
      '<span class="tag">project: ' + esc(nameOf(entry.parent_dir || '') || entry.parent_dir || '') + '</span>';
  }

  function similarTagHtml(f) {
    var html = '';
    if (f.similarity != null) {
      html += '<span class="tag similar">Giống ' + fmtNum(f.similarity) + '%</span>';
    }
    if (f.width && f.height) {
      html += '<span class="tag">' + fmtNum(f.width) + '×' + fmtNum(f.height) + '</span>';
    }
    if (f.dhash) {
      html += '<span class="tag" title="dHash: ' + esc(f.dhash) + '">dHash</span>';
    }
    return html;
  }
  var COMPARE_LABELS = {
    duplicate_in_b: 'A đã có ở B', only_a: 'Chỉ có ở A', only_b: 'Chỉ có ở B'
  };
  function compareTagHtml(entry) {
    var html = '<span class="tag compare-' + esc(entry.status || '') + '">' +
      esc(COMPARE_LABELS[entry.status] || entry.status || '') + '</span>';
    if (entry.counterpart) {
      html += '<span class="tag" title="Bản trùng ở B: ' +
        esc(displayPath(entry.counterpart)) + '">ở B: ' +
        esc(Fmt.shortenPathMiddle(entry.counterpart, 42)) + '</span>';
    }
    return html;
  }
  function displayedCompareEntries() {
    var filter = els.compareFilter.value;
    if (filter === 'all') return compareEntries;
    return compareEntries.filter(function (e) { return e.status === filter; });
  }

  /* ================= Rows / rendering ================= */
  function displayedGroups() {
    if (!els.onlySensitive.checked) return groups;
    return groups.filter(function (g) {
      return g.files.some(function (f) { return findingsByPath.has(f.path); });
    });
  }
  function rebuildRows() {
    allFilesById = new Map();
    if (view === 'dup') {
      groups.forEach(function (g) {
        g.files.forEach(function (f) { allFilesById.set(f.id, f); });
      });
      var dg = displayedGroups();
      rows = VL.flattenGroups(dg);
      fileIds = VL.fileIdsOf(dg);
    } else if (view === 'sensitive') {
      findings.forEach(function (f) { allFilesById.set(f.id, f); });
      rows = findings.map(function (f, i) {
        return { type: 'file', group: null, groupIndex: i, file: f, fileIndex: i };
      });
      fileIds = findings.map(function (f) { return f.id; });
    } else if (view === 'library') {
      libraryEntries.forEach(function (f) { allFilesById.set(f.id, f); });
      rows = libraryEntries.map(function (f, i) {
        return { type: 'file', group: null, groupIndex: i, file: f, fileIndex: i };
      });
      fileIds = libraryEntries.map(function (f) { return f.id; });
    } else if (view === 'disk') {
      var shown = displayedDiskEntries();
      diskEntries.forEach(function (f) { allFilesById.set(f.id, f); });
      rows = shown.map(function (f, i) {
        return { type: 'file', group: null, groupIndex: i, file: f, fileIndex: i };
      });
      fileIds = shown.map(function (f) { return f.id; });
    } else if (view === 'similar') {
      similarGroups.forEach(function (g) {
        g.files.forEach(function (f) { allFilesById.set(f.id, f); });
      });
      rows = VL.flattenGroups(similarGroups);
      fileIds = VL.fileIdsOf(similarGroups);
    } else {
      var shownCompare = displayedCompareEntries();
      compareEntries.forEach(function (f) { allFilesById.set(f.id, f); });
      rows = shownCompare.map(function (f, i) {
        return { type: 'file', group: null, groupIndex: i, file: f, fileIndex: i };
      });
      fileIds = shownCompare.map(function (f) { return f.id; });
    }
    rowIndexByFileIndex = [];
    rows.forEach(function (r, i) {
      if (r.type === 'file') rowIndexByFileIndex[r.fileIndex] = i;
    });
    var st = state();
    if (st.focusedIndex >= fileIds.length) st.focusedIndex = fileIds.length - 1;
    if (st.anchorIndex >= fileIds.length) st.anchorIndex = fileIds.length - 1;
  }

  function fileRowHtml(row) {
    var f = row.file;
    var st = state();
    var ext = extOf(f);
    var cat = extCategory(ext);
    var checked = st.checkedIds.has(f.id);
    var finding = view === 'sensitive' ? f : findingsByPath.get(f.path);
    var tags = '';
    if (checked) tags += '<span class="tag marked">Đã đánh dấu</span>';
    if (st.cutIds.has(f.id)) tags += '<span class="tag">Cắt</span>';
    tags += sensitiveBadgeHtml(finding);
    if (view === 'library') tags += libraryTagHtml(f);
    if (view === 'disk') tags += diskTagHtml(f);
    if (view === 'similar') tags += similarTagHtml(f);
    if (view === 'compare') tags += compareTagHtml(f);
    if (f._hardlinked) tags += '<span class="tag hardlink">Đã là hardlink</span>';
    if (f._tagHtml) tags += f._tagHtml;
    if (!tags) tags = '—';
    var nameHtml;
    if (renamingId === f.id) {
      nameHtml = '<input class="rename-input" data-rename-for="' + esc(f.id) +
        '" value="' + esc(f.name) + '" aria-label="Tên mới">';
    } else {
      nameHtml = '<span class="ext-badge ' + cat + '">' +
        esc((f._isDir ? 'DIR' : (ext || 'FILE').toUpperCase()).slice(0, 5)) +
        '</span><span class="name-text" title="' + esc(displayPath(f.path)) + '">' + esc(f.name) + '</span>';
    }
    var cls = 'row-file ' + (row.groupIndex % 2 ? 'gb' : 'ga') +
      (st.selectedIds.has(f.id) ? ' selected' : '') +
      (st.focusedIndex === row.fileIndex ? ' focused' : '') +
      (st.cutIds.has(f.id) ? ' cut' : '');
    return '<div class="' + cls + '" data-id="' + esc(f.id) + '" data-file-index="' + row.fileIndex + '">' +
      '<div class="cell check"><input type="checkbox" class="row-check" data-id="' + esc(f.id) + '"' +
        (checked ? ' checked' : '') + ' aria-label="Đánh dấu xóa ' + esc(f.name) + '"></div>' +
      '<div class="cell name-cell">' + nameHtml + '</div>' +
      '<div class="cell dir" title="' + esc(displayPath(f.parent_dir || '')) + '">' + esc(displayPath(f.parent_dir || '')) + '</div>' +
      '<div class="cell size">' + esc(fmtBytes(f.size)) + '</div>' +
      '<div class="cell date">' + esc(fmtDate(f.modified_ms)) + '</div>' +
      '<div class="cell status">' + tags + '</div>' +
      '</div>';
  }
  function groupRowHtml(row) {
    var g = row.group;
    if (g._kind === 'similar') {
      return '<div class="row-group"><span>Nhóm ảnh giống ' + (row.groupIndex + 1) + '</span>' +
        '<span>' + fmtNum(g.files.length) + ' ảnh</span>' +
        '<span>khoảng cách dHash tối đa ' + fmtNum(g.max_distance || 0) + '/64</span>' +
        '<span class="save">giữ ảnh lớn nhất tiết kiệm khoảng ' +
        esc(fmtBytes(g.reclaimable_bytes || 0)) + '</span></div>';
    }
    var each = g.size != null ? g.size : (g.files[0] ? g.files[0].size : 0);
    var reclaim = g.reclaimable_bytes != null
      ? g.reclaimable_bytes : each * Math.max(0, g.files.length - 1);
    return '<div class="row-group"><span>Nhóm ' + (row.groupIndex + 1) + '</span>' +
      '<span>' + fmtNum(g.files.length) + ' file</span>' +
      '<span>mỗi file ' + esc(fmtBytes(each)) + '</span>' +
      '<span class="save">tiết kiệm được ' + esc(fmtBytes(reclaim)) + '</span></div>';
  }

  function renderRows() {
    var range = VL.computeRange({
      scrollTop: els.viewport.scrollTop,
      viewportHeight: els.viewport.clientHeight,
      rowHeight: ROW_H,
      total: rows.length,
      overscan: OVERSCAN
    });
    els.spacer.style.height = range.totalHeight + 'px';
    els.rows.style.transform = 'translateY(' + range.offsetTop + 'px)';
    var html = '';
    for (var i = range.start; i < range.end; i++) {
      html += rows[i].type === 'group' ? groupRowHtml(rows[i]) : fileRowHtml(rows[i]);
    }
    els.rows.innerHTML = html;
    els.emptyState.hidden = rows.length > 0;
    if (renamingId && renameFocusPending) {
      var input = els.rows.querySelector('.rename-input');
      if (input) {
        renameFocusPending = false;
        input.focus();
        var dot = input.value.lastIndexOf('.');
        input.setSelectionRange(0, dot > 0 ? dot : input.value.length);
      }
    }
  }
  function scheduleRender() {
    if (renderScheduled) return;
    renderScheduled = true;
    setTimeout(function () {
      renderScheduled = false;
      rebuildRows();
      renderRows();
      updateStatus();
      updateTabs();
    }, 120);
  }
  function refresh(keepScroll) {
    rebuildRows();
    if (!keepScroll) els.viewport.scrollTop = 0;
    renderRows();
    updateStatus();
    updateTabs();
  }
  function ensureFocusedVisible() {
    var st = state();
    if (st.focusedIndex < 0) return;
    var ri = rowIndexByFileIndex[st.focusedIndex];
    if (ri == null) return;
    var top = ri * ROW_H;
    var vp = els.viewport;
    if (top < vp.scrollTop) vp.scrollTop = top;
    else if (top + ROW_H > vp.scrollTop + vp.clientHeight) {
      vp.scrollTop = top + ROW_H - vp.clientHeight;
    }
  }

  function sumSizes(ids) {
    var total = 0;
    ids.forEach(function (id) {
      var f = allFilesById.get(id);
      if (f) total += Number(f.size) || 0;
    });
    return total;
  }
  function updateStatus() {
    var st = state();
    els.statusBar.textContent =
      'Đã chọn ' + fmtNum(st.selectedIds.size) + ' file (' + fmtBytes(sumSizes(st.selectedIds)) + ')' +
      '  |  Đánh dấu xóa: ' + fmtNum(st.checkedIds.size) + ' file (' + fmtBytes(sumSizes(st.checkedIds)) + ')' +
      '  |  Tổng trùng ' + fmtNum(groups.length) + ' nhóm' +
      '  |  File nhạy cảm: ' + fmtNum(findings.length) +
      '  |  Thư viện: ' + fmtNum(libraryEntries.length) + ' thư mục (' +
      fmtBytes(Tools.libraryTotals(libraryEntries).totalBytes) + ')' +
      '  |  Dọn đĩa: ' + fmtNum(diskEntries.length) + ' mục' +
      '  |  Ảnh giống: ' + fmtNum(similarGroups.length) + ' nhóm' +
      '  |  A/B: ' + fmtNum(compareEntries.length) + ' mục' +
      '  |  Bỏ qua (lỗi): ' + fmtNum(skippedCount);
    var effective = st.checkedIds.size > 0 ? st.checkedIds.size : st.selectedIds.size;
    els.btnDelete.textContent = '🗑 Xóa đã chọn (' + fmtNum(effective) + ')';
  }
  function updateTabs() {
    els.tabDup.classList.toggle('active', view === 'dup');
    els.tabSensitive.classList.toggle('active', view === 'sensitive');
    els.tabLibrary.classList.toggle('active', view === 'library');
    els.tabDisk.classList.toggle('active', view === 'disk');
    els.tabSimilar.classList.toggle('active', view === 'similar');
    els.tabCompare.classList.toggle('active', view === 'compare');
    els.tabDup.setAttribute('aria-selected', view === 'dup');
    els.tabSensitive.setAttribute('aria-selected', view === 'sensitive');
    els.tabLibrary.setAttribute('aria-selected', view === 'library');
    els.tabDisk.setAttribute('aria-selected', view === 'disk');
    els.tabSimilar.setAttribute('aria-selected', view === 'similar');
    els.tabCompare.setAttribute('aria-selected', view === 'compare');
    els.tabSensitive.textContent = 'File nhạy cảm (' + fmtNum(findings.length) + ')';
    els.tabLibrary.textContent = 'Thư viện (' + fmtNum(libraryEntries.length) + ')';
    els.tabDisk.textContent = 'Dọn đĩa (' + fmtNum(diskEntries.length) + ')';
    els.tabSimilar.textContent = 'Ảnh gần giống (' + fmtNum(similarGroups.length) + ')';
    els.tabCompare.textContent = 'So sánh A/B (' + fmtNum(compareEntries.length) + ')';
    els.onlySensitiveWrap.style.visibility = view === 'dup' ? '' : 'hidden';
    var autoDisabled = view !== 'dup' && view !== 'similar';
    els.autoMode.disabled = autoDisabled;
    els.btnAuto.disabled = autoDisabled;
    els.autoNote.textContent = autoDisabled
      ? 'Tự động chọn chỉ áp dụng ở tab File trùng / Ảnh gần giống.'
      : (view === 'similar'
        ? 'Ảnh gần giống không phải trùng hệt; không tự tick file nhạy cảm.'
        : 'Không tự tick file nhạy cảm.');
    els.btnHardlink.disabled = view !== 'dup' || scanning !== null;
    document.querySelectorAll('[data-tab-panel]').forEach(function (panel) {
      panel.hidden = panel.getAttribute('data-tab-panel') !== view;
    });
    document.querySelectorAll('#advancedPanel [data-views]').forEach(function (row) {
      row.style.display =
        row.getAttribute('data-views').split(' ').indexOf(view) >= 0 ? '' : 'none';
    });
    try { localStorage.setItem('dup-cleaner-view', view); } catch (e) { /* bỏ qua */ }
  }
  function switchView(next) {
    if (view === next) { refresh(true); return; }
    view = next;
    renamingId = null;
    refresh(false);
    updatePreview();
  }

  function focusedFile() {
    var st = state();
    if (st.focusedIndex < 0 || st.focusedIndex >= fileIds.length) return null;
    return allFilesById.get(fileIds[st.focusedIndex]) || null;
  }
  /* Tập xóa hiệu lực: checked nếu không rỗng, ngược lại selected. */
  function effectiveDeleteIds() {
    var st = state();
    return st.checkedIds.size > 0 ? new Set(st.checkedIds) : new Set(st.selectedIds);
  }
  function selectedOrFocusedIds() {
    var st = state();
    if (st.selectedIds.size > 0) return new Set(st.selectedIds);
    var f = focusedFile();
    return f ? new Set([f.id]) : new Set();
  }
  function pathsOf(ids) {
    var paths = [];
    ids.forEach(function (id) {
      var f = allFilesById.get(id);
      if (f) paths.push(f.path);
    });
    return paths;
  }

  /* ================= Dữ liệu demo (chỉ ngoài Tauri) ================= */
  var DAY = 86400000;
  var NOW = Date.now();
  function demoFile(path, size, daysAgo) {
    return normalizeFile({
      path: path, size: size, modified_ms: NOW - daysAgo * DAY
    });
  }
  function demoGroups() {
    var raw = [
      [5242880, [
        ['D:\\Ảnh gia đình\\Tết 2025\\ảnh cả nhà.jpg', 320],
        ['D:\\Sao lưu\\Ảnh\\ảnh cả nhà (bản sao).jpg', 40],
        ['E:\\Ổ cứng cũ\\IMG_2025\\ảnh cả nhà.jpg', 320]
      ]],
      [734003200, [
        ['D:\\Video\\Quay màn hình\\hướng dẫn cài đặt.mp4', 150],
        ['D:\\Tải xuống\\hướng dẫn cài đặt.mp4', 12]
      ]],
      [482344, [
        ['D:\\Tài liệu\\Báo cáo quý 4.docx', 90],
        ['D:\\Tài liệu\\Bản nháp\\Báo cáo quý 4.docx', 30],
        ['C:\\Users\\Kha\\Desktop\\Báo cáo quý 4 - gửi sếp.docx', 5]
      ]],
      [15728640, [
        ['D:\\Phần mềm\\bộ cài đặt.zip', 200],
        ['D:\\Tải xuống\\bộ cài đặt (1).zip', 3]
      ]],
      [2097152, [
        ['D:\\Tài liệu\\Quy trình nội bộ.pdf', 400],
        ['D:\\Chia sẻ\\Quy trình nội bộ.pdf', 60]
      ]],
      [4096, [
        ['D:\\Ghi chú\\mật khẩu các tài khoản.txt', 20],
        ['D:\\Sao lưu\\mật khẩu các tài khoản.txt', 18],
        ['C:\\Users\\Kha\\Documents\\ghi chú quan trọng.txt', 2]
      ]],
      [1048576, [
        ['D:\\Ảnh chụp màn hình\\lỗi đăng nhập.png', 45],
        ['D:\\Ảnh chụp màn hình\\bản sao\\lỗi đăng nhập.png', 44]
      ]],
      [262144, [
        ['D:\\Kế toán\\bảng lương tháng 11.xlsx', 25],
        ['D:\\Kế toán\\Lưu trữ\\bảng lương tháng 11.xlsx', 25],
        ['E:\\Sao lưu kế toán\\bảng lương tháng 11.xlsx', 10]
      ]]
    ];
    return raw.map(function (entry, gi) {
      return normalizeGroup({
        id: 'demo-group-' + gi,
        hash: 'demo-hash-' + gi,
        size: entry[0],
        files: entry[1].map(function (f) { return demoFile(f[0], entry[0], f[1]); })
      });
    });
  }
  function demoFindings() {
    var raw = [
      {
        path: 'D:\\Ghi chú\\mật khẩu các tài khoản.txt', size: 4096, days: 20,
        counts: { password: 3, email: 2, phone: 1, api_key: 1, db_connection: 1 },
        filename_flag: true, git_status: 'tracked', git_root: 'D:\\Ghi chú',
        password_lines: [2, 5, 9], email_lines: [3, 7], phone_lines: [11],
        masked_hints: [
          'Dòng 2: password = ••••',
          'Dòng 3: email k***@gmail.com',
          'Dòng 11: SĐT 09••••••78'
        ]
      },
      {
        path: 'D:\\Tài liệu\\Bản nháp\\Báo cáo quý 4.docx', size: 482344, days: 30,
        counts: { password: 0, email: 4, phone: 2 }, filename_flag: false,
        git_status: 'untracked', git_root: 'D:\\Tài liệu',
        password_lines: [], email_lines: [14, 22, 31, 40], phone_lines: [18, 35],
        masked_hints: ['Email t***@congty.vn (4 lần)', 'SĐT 03••••••21 (2 lần)']
      },
      {
        path: 'D:\\Kế toán\\bảng lương tháng 11.xlsx', size: 262144, days: 25,
        counts: { password: 0, email: 12, phone: 12 }, filename_flag: false,
        git_status: 'ignored', git_root: 'D:\\Kế toán',
        password_lines: [], email_lines: [2, 3, 4], phone_lines: [2, 3, 4],
        masked_hints: ['Cột email nhân viên: a***@congty.vn …', 'Cột SĐT nhân viên: 09••••••45 …']
      },
      {
        path: 'D:\\Ghi chú\\danh bạ khách hàng.csv', size: 8192, days: 8,
        counts: { password: 0, email: 25, phone: 30 }, filename_flag: false,
        git_status: 'no_repo',
        password_lines: [], email_lines: [2, 3, 4, 5], phone_lines: [2, 3, 4, 5],
        masked_hints: ['Email khách hàng: m***@example.com …', 'SĐT khách hàng: 08••••••90 …']
      }
    ];
    return raw.map(function (r, i) {
      return normalizeFinding({
        id: 'demo-finding-' + i,
        path: r.path, size: r.size, modified_ms: NOW - r.days * DAY,
        counts: r.counts, filename_flag: r.filename_flag,
        password_lines: r.password_lines, email_lines: r.email_lines,
        phone_lines: r.phone_lines, masked_hints: r.masked_hints,
        git_status: r.git_status || null, git_root: r.git_root || null
      });
    });
  }
  function demoLibrary() {
    var raw = [
      ['D:\\Code\\fintrack\\node_modules', 812646400, 48213, 6],
      ['D:\\Code\\api-server\\target', 734003200, 3210, 12],
      ['D:\\Code\\shop-web\\node_modules', 629145600, 39540, 20],
      ['D:\\Code\\data-tools\\.venv', 419430400, 18230, 45],
      ['D:\\Code\\legacy-php\\vendor', 157286400, 9120, 90],
      ['D:\\Code\\mobile-app\\Pods', 125829120, 6400, 30],
      ['D:\\Code\\fintrack\\.next', 104857600, 2100, 2]
    ];
    return raw.map(function (r) {
      return normalizeFile({
        path: r[0], size: r[1], file_count: r[2],
        modified_ms: NOW - r[3] * DAY, kind: nameOf(r[0]).toLowerCase(),
        extension: '', _isDir: true
      });
    });
  }
  function demoDisk() {
    var raw = [
      ['D:\\Video\\Quay màn hình\\hướng dẫn cài đặt.mp4', 734003200, 150, ['large', 'old'], ''],
      ['E:\\Ổ cứng cũ\\backup-2023.zip', 524288000, 700, ['large', 'old'], ''],
      ['D:\\Tài liệu\\báo cáo cũ 2022.docx', 482344, 900, ['old'], ''],
      ['D:\\Tải xuống\\file-tai-loi.tmp', 0, 3, ['zero'], ''],
      ['D:\\Ảnh\\Thư mục trống', 0, 60, ['empty_dir'], ''],
      ['C:\\Users\\Kha\\Desktop\\Phần mềm cũ.lnk', 1024, 400, ['broken_link', 'old'],
        'D:\\Phần mềm đã gỡ\\app.exe']
    ];
    return raw.map(function (r) {
      return normalizeFile({
        path: r[0], size: r[1], modified_ms: NOW - r[2] * DAY,
        kind: r[3][0], kinds: r[3], detail: r[4],
        _isDir: r[3].indexOf('empty_dir') >= 0
      });
    });
  }
  function demoSimilar() {
    var raw = [
      [12, [
        ['D:\\Ảnh gia đình\\Tết 2025\\ảnh cả nhà.jpg', 5242880, 4032, 3024, 100, 320],
        ['D:\\Ảnh gia đình\\Tết 2025\\ảnh cả nhà (nén).jpg', 1048576, 1920, 1440, 97, 300],
        ['E:\\Sao lưu\\ảnh cả nhà nhỏ.jpg', 262144, 960, 720, 95, 280]
      ]],
      [8, [
        ['D:\\Ảnh chụp màn hình\\hóa đơn.png', 2097152, 2560, 1440, 100, 90],
        ['D:\\Ảnh chụp màn hình\\hóa đơn (2).png', 2090000, 2560, 1440, 99, 89]
      ]]
    ];
    return raw.map(function (entry, gi) {
      return normalizeSimilarGroup({
        id: 'demo-similar-' + gi,
        max_distance: entry[0],
        files: entry[1].map(function (f, fi) {
          return normalizeFile({
            path: f[0], size: f[1], width: f[2], height: f[3],
            similarity: f[4], modified_ms: NOW - f[5] * DAY,
            dhash: 'demo' + gi + fi + '0123456789ab'
          });
        })
      });
    });
  }
  function demoCompare() {
    var raw = [
      ['D:\\Tài liệu\\Báo cáo quý 4.docx', 482344, 'a', 'duplicate_in_b',
        'E:\\Sao lưu\\Tài liệu\\Báo cáo quý 4.docx', 90],
      ['D:\\Ảnh gia đình\\Tết 2025\\ảnh cả nhà.jpg', 5242880, 'a', 'duplicate_in_b',
        'E:\\Sao lưu\\Ảnh\\ảnh cả nhà.jpg', 320],
      ['D:\\Tài liệu\\Kế hoạch 2027.docx', 131072, 'a', 'only_a', '', 2],
      ['E:\\Sao lưu\\Ảnh cũ\\quét giấy tờ.pdf', 3145728, 'b', 'only_b', '', 700]
    ];
    return raw.map(function (r) {
      return normalizeFile({
        path: r[0], size: r[1], side: r[2], status: r[3],
        counterpart: r[4], modified_ms: NOW - r[5] * DAY
      });
    });
  }
  function demo50k() {
    var exts = ['jpg', 'mp4', 'docx', 'zip', 'pdf', 'png', 'xlsx', 'txt'];
    var result = [];
    for (var g = 0; g < 10000; g++) {
      var ext = exts[g % exts.length];
      var size = 1024 * (10 + (g % 5000));
      var files = [];
      for (var i = 0; i < 5; i++) {
        files.push(demoFile(
          'D:\\Mẫu 50k\\Nhóm ' + g + '\\thư mục ' + i + '\\tệp mẫu ' + g + '.' + ext,
          size, (g + i) % 700));
      }
      result.push(normalizeGroup({ id: 'demo50k-' + g, size: size, files: files }));
    }
    return result;
  }

  /* ================= Preview ================= */
  function previewMetaHtml(p) {
    return '<table class="meta">' +
      '<tr><td>Tên</td><td>' + esc(p.name || '') + '</td></tr>' +
      '<tr><td>Thư mục</td><td>' + esc(displayPath(p.parent_dir || '')) + '</td></tr>' +
      '<tr><td>Dung lượng</td><td>' + esc(fmtBytes(p.size)) + '</td></tr>' +
      '<tr><td>Ngày sửa</td><td>' + esc(fmtDate(p.modified_ms)) + '</td></tr>' +
      '<tr><td>Loại</td><td>' + esc((p.extension || '').toUpperCase() || '—') + '</td></tr>' +
      '<tr><td>Đường dẫn</td><td>' + esc(displayPath(p.path || '')) + '</td></tr></table>';
  }
  function sensitivePreviewHtml(finding) {
    if (!finding) return '';
    var hints = (finding.masked_hints || []).map(function (h) {
      return '<li>' + esc(h) + '</li>';
    }).join('');
    var html = '<p>' + sensitiveBadgeHtml(finding) + '</p>' +
      (hints ? '<div><b>Gợi ý đã che:</b><ul class="hints">' + hints + '</ul></div>' : '');
    if (finding.git_status) {
      html += '<p><b>Git:</b> ' + esc(Tools.gitStatusLabel(finding.git_status)) +
        (finding.git_root
          ? '<br><span class="hint">Repo: ' + esc(displayPath(finding.git_root)) + '</span>'
          : '') + '</p>';
      if (finding.git_status === 'tracked') {
        html += '<p class="alert-warn" style="border-radius:8px;padding:8px 10px">' +
          '⚠ File này đã nằm trong lịch sử Git. Thêm vào .gitignore không gỡ ' +
          'được bản đã commit — hãy gỡ khỏi repo và đổi mật khẩu/token.</p>';
      }
      if (finding.git_status === 'untracked' && finding.git_root) {
        html += '<p><button type="button" class="btn small" data-add-gitignore="' +
          esc(finding.id) + '">Thêm vào .gitignore</button></p>';
      }
    }
    html += '<p class="hint">Giá trị thật không bao giờ được hiển thị.</p>';
    return html;
  }
  function requestAddGitignore(finding) {
    if (!finding || !finding.git_root) return;
    var relative = finding.git_relative ||
      finding.path.slice(finding.git_root.length).replace(/^[\\/]+/, '').replace(/\\/g, '/');
    var gitignorePath = joinPath(finding.git_root, '.gitignore');
    askConfirm('Thêm vào .gitignore?',
      '<p>Chương trình sẽ sửa file:</p><p><b>' + esc(displayPath(gitignorePath)) +
      '</b></p><p>Thêm dòng:</p><p><code>/' + esc(relative) + '</code></p>' +
      '<p class="hint">Chỉ sửa .gitignore, không chạy git rm/commit/push. ' +
      'File vẫn còn trên đĩa.</p>',
      'Thêm vào .gitignore',
      function () {
        if (!isTauri) {
          finding.git_status = 'ignored';
          refresh(true);
          updatePreview();
          demoToast('Đã thêm (demo) /' + relative + ' vào .gitignore mẫu.');
          return;
        }
        invoke('add_to_gitignore', {
          repoRoot: finding.git_root, relativePath: relative
        }).then(function (res) {
          finding.git_status = 'ignored';
          refresh(true);
          updatePreview();
          toast(res && res.already_present
            ? 'Dòng đã có sẵn trong .gitignore.'
            : 'Đã thêm ' + (res ? res.added_line : '/' + relative) + ' vào .gitignore.');
        }).catch(function (err) {
          toast('Không sửa được .gitignore: ' + err, true);
        });
      },
      [{ path: finding.path, name: finding.name, size: finding.size }]);
  }
  function renderPreview(p, finding) {
    els.previewName.textContent = p ? displayPath(p.path) : '—';
    els.previewName.title = p ? displayPath(p.path) : '';
    if (!p) {
      els.previewBody.innerHTML = '<p class="hint">Chọn một file để xem trước.</p>';
      return;
    }
    var ext = extOf(p);
    var cat = extCategory(ext);
    var html = '';
    if (p.is_image || cat === 'image') {
      if (isTauri) {
        html += '<img alt="Ảnh xem trước" src="' + esc(convertFileSrc(p.path)) + '">';
      } else {
        html += '<div class="empty" style="position:static;min-height:140px;border:1px dashed var(--border);border-radius:8px">' +
          '🖼 Ảnh mẫu (demo) — ' + esc(p.name) + '</div>';
      }
    }
    html += sensitivePreviewHtml(finding);
    if (p.width && p.height) {
      html += '<p><b>Kích thước ảnh:</b> ' + fmtNum(p.width) + '×' + fmtNum(p.height) +
        (p.similarity != null ? ' · giống ' + fmtNum(p.similarity) + '%' : '') +
        (p.dhash ? '<br><span class="hint">dHash: ' + esc(p.dhash) + '</span>' : '') + '</p>';
    }
    if (p.status && COMPARE_LABELS[p.status]) {
      html += '<p><b>So sánh A/B:</b> ' + esc(COMPARE_LABELS[p.status]) +
        (p.counterpart
          ? '<br><span class="hint">Bản trùng ở B: ' + esc(displayPath(p.counterpart)) + '</span>'
          : '') + '</p>';
    }
    if (p.text_preview) {
      var text = finding ? maskText(p.text_preview) : p.text_preview;
      html += '<pre>' + esc(text) + '</pre>';
    }
    html += previewMetaHtml(p);
    els.previewBody.innerHTML = html;
  }
  function updatePreview() {
    if (!previewVisible) return;
    var f = focusedFile();
    var token = ++previewToken;
    if (!f) { renderPreview(null, null); return; }
    var finding = findingsByPath.get(f.path) ||
      (view === 'sensitive' ? f : null);
    if (!isTauri) {
      var p = {
        path: f.path, name: f.name, parent_dir: f.parent_dir, size: f.size,
        modified_ms: f.modified_ms, extension: extOf(f),
        is_image: extCategory(extOf(f)) === 'image', text_preview: null,
        width: f.width, height: f.height, similarity: f.similarity,
        dhash: f.dhash, status: f.status, counterpart: f.counterpart
      };
      if (finding) {
        p.text_preview = maskText(
          'Ghi chú mẫu (demo, đã che):\npassword = ••••\nemail: k***@gmail.com\nSĐT: 09••••••78');
      } else if (['txt', 'md', 'csv', 'log'].indexOf(extOf(f)) >= 0) {
        p.text_preview = 'Nội dung mẫu (demo) của ' + f.name + '.\nĐây không phải file thật.';
      }
      renderPreview(p, finding);
      return;
    }
    renderPreview({
      path: f.path, name: f.name, parent_dir: f.parent_dir, size: f.size,
      modified_ms: f.modified_ms, extension: extOf(f), is_image: false, text_preview: null,
      width: f.width, height: f.height, similarity: f.similarity,
      dhash: f.dhash, status: f.status, counterpart: f.counterpart
    }, finding);
    invoke('get_preview', { path: f.path }).then(function (p) {
      if (token !== previewToken) return;
      renderPreview(normalizeFile(p), finding);
    }).catch(function () { /* giữ metadata cơ bản */ });
  }

  /* ================= Cập nhật state sau xóa/rename/paste ================= */
  function removePathsFromState(paths) {
    var pathSet = new Set(paths);
    var removedIds = new Set();
    groups.forEach(function (g) {
      g.files.forEach(function (f) { if (pathSet.has(f.path)) removedIds.add(f.id); });
    });
    findings.forEach(function (f) { if (pathSet.has(f.path)) removedIds.add(f.id); });
    libraryEntries.forEach(function (f) { if (pathSet.has(f.path)) removedIds.add(f.id); });
    diskEntries.forEach(function (f) { if (pathSet.has(f.path)) removedIds.add(f.id); });
    similarGroups.forEach(function (g) {
      g.files.forEach(function (f) { if (pathSet.has(f.path)) removedIds.add(f.id); });
    });
    compareEntries.forEach(function (f) { if (pathSet.has(f.path)) removedIds.add(f.id); });
    groups = groups
      .map(function (g) {
        g.files = g.files.filter(function (f) { return !pathSet.has(f.path); });
        g.reclaimable_bytes = (g.size || 0) * Math.max(0, g.files.length - 1);
        return g;
      })
      .filter(function (g) { return g.files.length >= 2; });
    findings = findings.filter(function (f) { return !pathSet.has(f.path); });
    libraryEntries = libraryEntries.filter(function (f) { return !pathSet.has(f.path); });
    diskEntries = diskEntries.filter(function (f) { return !pathSet.has(f.path); });
    similarGroups = similarGroups
      .map(function (g) {
        g.files = g.files.filter(function (f) { return !pathSet.has(f.path); });
        return normalizeSimilarGroup(g);
      })
      .filter(function (g) { return g.files.length >= 2; });
    compareEntries = compareEntries.filter(function (f) { return !pathSet.has(f.path); });
    rebuildFindingsIndex();
    allStates().forEach(function (st) {
      removedIds.forEach(function (id) {
        st.selectedIds.delete(id);
        st.checkedIds.delete(id);
        st.cutIds.delete(id);
      });
    });
    if (renamingId && removedIds.has(renamingId)) renamingId = null;
  }
  function remapId(oldId, newId) {
    if (oldId === newId) return;
    allStates().forEach(function (st) {
      ['selectedIds', 'checkedIds', 'cutIds'].forEach(function (key) {
        if (st[key].has(oldId)) { st[key].delete(oldId); st[key].add(newId); }
      });
    });
    if (renamingId === oldId) renamingId = newId;
  }
  function applyRename(oldPath, newPath) {
    var newName = nameOf(newPath);
    var newParent = parentOf(newPath);
    function patch(f) {
      if (f.path !== oldPath) return;
      var oldId = f.id;
      f.path = newPath;
      f.name = newName;
      f.parent_dir = newParent;
      f.extension = extOf(f);
      if (oldId === oldPath) { f.id = newPath; remapId(oldId, newPath); }
    }
    groups.forEach(function (g) { g.files.forEach(patch); });
    similarGroups.forEach(function (g) { g.files.forEach(patch); });
    findings.forEach(patch);
    libraryEntries.forEach(patch);
    diskEntries.forEach(patch);
    compareEntries.forEach(patch);
    rebuildFindingsIndex();
  }

  /* ===== Danh sách file mở rộng trong modal xác nhận =====
     items: {path, name, size, note}. Mặc định thu gọn; 1 mục hiện luôn.
     Render tối đa Tools.MODAL_LIST_LIMIT dòng, ghi rõ hiển thị X/N. */
  var fileListSeq = 0;
  var fileListPaths = {};
  function fileListItemHtml(item) {
    var path = displayPath(item.path || '');
    var name = item.name || nameOf(item.path || '');
    return '<div class="file-list-item">' +
      '<div class="file-list-name">' + esc(name) +
      (item.size != null
        ? ' <span class="file-list-size">(' + esc(fmtBytes(item.size)) + ')</span>' : '') +
      '</div><div class="file-list-path">' + esc(path) + '</div>' +
      (item.note
        ? '<div class="file-list-path">' + esc(item.note) + '</div>' : '') +
      '</div>';
  }
  function fileListHtml(items) {
    var list = items || [];
    if (!list.length) return '';
    if (list.length === 1) {
      return '<div class="file-list-wrap"><div class="file-list">' +
        fileListItemHtml(list[0]) + '</div></div>';
    }
    var model = Tools.modalListModel(list);
    var id = 'fileList' + (++fileListSeq);
    fileListPaths[id] = list.map(function (item) {
      return displayPath(item.path || '');
    });
    return '<div class="file-list-wrap">' +
      '<div class="file-list-head">' +
      '<button type="button" class="btn small" data-toggle-file-list="' + id +
      '" aria-expanded="false">Xem danh sách (' + fmtNum(model.total) +
      ' file) ▾</button>' +
      '<button type="button" class="btn small" data-copy-file-list="' + id +
      '">Sao chép danh sách đường dẫn</button></div>' +
      '<div class="file-list" id="' + id + '" hidden>' +
      model.items.map(fileListItemHtml).join('') +
      (model.hidden > 0
        ? '<div class="file-list-note">Hiển thị ' + fmtNum(model.shown) + '/' +
          fmtNum(model.total) + ' mục đầu tiên — sao chép danh sách để lấy đủ ' +
          fmtNum(model.total) + ' đường dẫn.</div>' : '') +
      '</div></div>';
  }
  function copyPathList(paths) {
    if (!paths.length) return;
    if (!isTauri) {
      var text = paths.join('\r\n');
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(function () {
          demoToast('Đã copy ' + paths.length + ' đường dẫn mẫu.');
        }).catch(function () { demoToast('Không copy được (trình duyệt chặn).'); });
      } else {
        demoToast('Đã copy (demo) ' + paths.length + ' đường dẫn mẫu.');
      }
      return;
    }
    invoke('copy_paths_text', { paths: paths }).then(function () {
      toast('Đã copy ' + paths.length + ' đường dẫn.');
    }).catch(function (err) { toast('Copy đường dẫn thất bại: ' + err, true); });
  }
  document.addEventListener('click', function (e) {
    if (!e.target.closest) return;
    var toggle = e.target.closest('[data-toggle-file-list]');
    if (toggle) {
      var box = document.getElementById(toggle.getAttribute('data-toggle-file-list'));
      if (box) {
        box.hidden = !box.hidden;
        toggle.setAttribute('aria-expanded', String(!box.hidden));
        toggle.textContent = toggle.textContent.replace(
          box.hidden ? 'Thu gọn danh sách' : 'Xem danh sách',
          box.hidden ? 'Xem danh sách' : 'Thu gọn danh sách')
          .replace(box.hidden ? '▴' : '▾', box.hidden ? '▾' : '▴');
      }
      return;
    }
    var copyBtn = e.target.closest('[data-copy-file-list]');
    if (copyBtn) {
      copyPathList(fileListPaths[copyBtn.getAttribute('data-copy-file-list')] || []);
    }
  });

  /* ================= Modal xác nhận chung ================= */
  var pendingConfirm = null;
  function askConfirm(title, bodyHtml, okText, onOk, items) {
    pendingConfirm = onOk;
    els.confirmTitle.textContent = title;
    els.confirmBody.innerHTML = bodyHtml + fileListHtml(items);
    els.btnConfirmOk.textContent = okText || 'Đồng ý';
    els.confirmOverlay.hidden = false;
    els.btnConfirmCancel.focus();
  }
  function closeConfirm() {
    els.confirmOverlay.hidden = true;
    pendingConfirm = null;
  }

  /* ================= Xóa (modal xác nhận, không bao giờ xóa im lặng) ================= */
  function requestDelete(ids, permanent) {
    if (!ids || ids.size === 0) {
      toast('Chưa chọn file nào để xóa. Tick ô xóa hoặc bôi đen file trước.', true);
      return;
    }
    var paths = pathsOf(ids);
    if (!paths.length) return;
    var dirPaths = paths.filter(function (p) {
      var f = null;
      ids.forEach(function (id) {
        var item = allFilesById.get(id);
        if (item && item.path === p) f = item;
      });
      return f && f._isDir;
    });
    var pathSet = new Set(paths);
    var fully = Sel.fullySelectedGroups(groups, pathSet);
    var sensitiveCount = paths.filter(function (p) { return findingsByPath.has(p); }).length;
    var totalSize = sumSizes(ids);
    pendingDelete = {
      ids: new Set(ids), paths: paths, dirPaths: dirPaths, permanent: !!permanent
    };

    els.deleteModal.classList.toggle('permanent', !!permanent);
    els.modalTitle.textContent = permanent ? '⚠ Xóa vĩnh viễn?' : 'Xóa vào Recycle Bin?';
    var html = '<p>Sẽ xóa <b>' + paths.length + (dirPaths.length ? ' mục' : ' file') +
      '</b> (' + esc(fmtBytes(totalSize)) + ')' +
      (dirPaths.length
        ? ' trong đó ' + dirPaths.length + ' thư mục (xóa cả nội dung bên trong)' : '') +
      (permanent
        ? ' <b>vĩnh viễn, không khôi phục được</b>.'
        : ' vào <b>Recycle Bin</b> (khôi phục được).') + '</p>';
    if (fully.length > 0) {
      var example = fully[0].files[0] ? fully[0].files[0].name : '';
      html += '<p class="alert">⚠ Có ' + fully.length + ' nhóm bị chọn xóa 100% file' +
        (example ? ' (ví dụ: ' + esc(example) + ')' : '') +
        ' — xóa hết sẽ không còn bản nào của các file đó!</p>';
    }
    if (sensitiveCount > 0) {
      html += '<p class="alert-warn">⚠ Trong tập xóa có ' + sensitiveCount +
        ' file nhạy cảm (chứa mật khẩu / email / SĐT).</p>';
    }
    var deleteItems = [];
    ids.forEach(function (id) {
      var f = allFilesById.get(id);
      if (f) {
        deleteItems.push({
          path: f.path, name: f.name, size: f.size,
          note: f._isDir ? 'Thư mục — xóa cả nội dung bên trong' : ''
        });
      }
    });
    html += fileListHtml(deleteItems);
    els.modalBody.innerHTML = html;
    var needConfirm = !!permanent || fully.length > 0;
    els.modalConfirmWrap.hidden = !needConfirm;
    els.modalConfirmCheck.checked = false;
    els.modalConfirmText.textContent = permanent
      ? 'Tôi hiểu các file sẽ bị xóa vĩnh viễn và vẫn muốn xóa.'
      : 'Tôi hiểu có nhóm bị xóa toàn bộ và vẫn muốn xóa.';
    els.btnModalDelete.textContent = permanent ? 'Xóa vĩnh viễn' : 'Xóa (Recycle Bin)';
    els.btnModalDelete.disabled = needConfirm;
    els.modalOverlay.hidden = false;
    (needConfirm ? els.modalConfirmCheck : els.btnModalCancel).focus();
  }
  function closeModal() {
    els.modalOverlay.hidden = true;
    pendingDelete = null;
  }
  function performDelete() {
    if (!pendingDelete) return;
    var job = pendingDelete;
    closeModal();
    if (!isTauri) {
      removePathsFromState(job.paths);
      refresh(true);
      updatePreview();
      demoToast('Đã ' + (job.permanent ? 'xóa vĩnh viễn ' : 'đưa vào Recycle Bin ') +
        job.paths.length + ' file mẫu.');
      return;
    }
    var dirSet = new Set(job.dirPaths || []);
    var filePaths = job.paths.filter(function (p) { return !dirSet.has(p); });
    var jobs = [];
    if (filePaths.length) {
      jobs.push(invoke('delete_files', { paths: filePaths, permanent: job.permanent }));
    }
    if (dirSet.size) {
      jobs.push(invoke('delete_directories', {
        paths: Array.from(dirSet), permanent: job.permanent
      }));
    }
    Promise.all(jobs)
      .then(function (results) {
        var errors = [];
        var deletedPaths = [];
        results.forEach(function (res) {
          errors = errors.concat((res && res.errors) || []);
          deletedPaths = deletedPaths.concat((res && res.deleted) || []);
        });
        removePathsFromState(deletedPaths);
        refresh(true);
        updatePreview();
        toast('Đã xóa ' + deletedPaths.length +
          ' mục' + (job.permanent ? ' vĩnh viễn.' : ' vào Recycle Bin.'));
        errors.slice(0, 3).forEach(function (e) {
          toast('Không xóa được ' + displayPath(e.path) + ': ' + e.message, true);
        });
        if (errors.length > 3) toast('…và ' + (errors.length - 3) + ' lỗi khác.', true);
      })
      .catch(function (err) { toast('Xóa thất bại: ' + err, true); });
  }

  /* ================= Clipboard / mở file / rename ================= */
  function clipboardSet(isCut) {
    var ids = selectedOrFocusedIds();
    var paths = pathsOf(ids);
    if (!paths.length) { toast('Chưa chọn file nào.', true); return; }
    var st = state();
    if (!isTauri) {
      demoClipboard = { paths: paths.slice(), isCut: isCut };
      st.cutIds.clear();
      if (isCut) ids.forEach(function (id) { st.cutIds.add(id); });
      renderRows();
      demoToast('Đã ' + (isCut ? 'cắt' : 'sao chép') + ' ' + paths.length + ' file mẫu vào clipboard demo.');
      return;
    }
    invoke('clipboard_set_files', { paths: paths, isCut: isCut }).then(function () {
      st.cutIds.clear();
      if (isCut) {
        ids.forEach(function (id) { st.cutIds.add(id); });
        lastCutPaths = paths.slice();
      } else {
        lastCutPaths = [];
      }
      renderRows();
      toast('Đã ' + (isCut ? 'cắt' : 'sao chép') + ' ' + paths.length + ' file.');
    }).catch(function (err) { toast('Clipboard thất bại: ' + err, true); });
  }
  function paste() {
    var f = focusedFile();
    var targetDir = (f && f.parent_dir) || includeDirs[0] || '';
    if (!targetDir) {
      toast('Không biết dán vào đâu: hãy chọn một file hoặc thêm thư mục quét trước.', true);
      return;
    }
    if (!isTauri) {
      if (!demoClipboard || !demoClipboard.paths.length) {
        demoToast('Clipboard demo đang trống — Ctrl+C / Ctrl+X trước đã.');
        return;
      }
      var job = demoClipboard;
      if (job.isCut) {
        removePathsFromState(job.paths);
        demoClipboard = null;
        state().cutIds.clear();
        refresh(true);
        updatePreview();
        demoToast('Đã dán (di chuyển) ' + fmtNum(job.paths.length) + ' file mẫu vào ' + displayPath(targetDir) + '.');
      } else {
        var created = 0;
        job.paths.forEach(function (srcPath) {
          var srcName = nameOf(srcPath);
          var dot = srcName.lastIndexOf('.');
          var copyName = dot > 0
            ? srcName.slice(0, dot) + ' - Bản sao' + srcName.slice(dot)
            : srcName + ' - Bản sao';
          var copyPath = joinPath(targetDir, copyName);
          var group = groups.find(function (g) {
            return g.files.some(function (x) { return x.path === srcPath; });
          });
          var src = null;
          groups.forEach(function (g) {
            g.files.forEach(function (x) { if (x.path === srcPath) src = x; });
          });
          if (group && src && !group.files.some(function (x) { return x.path === copyPath; })) {
            group.files.push(normalizeFile({
              path: copyPath, size: src.size, modified_ms: Date.now()
            }));
            created++;
          }
        });
        refresh(true);
        demoToast('Đã dán ' + created + ' bản sao mẫu vào ' + targetDir + '.');
      }
      return;
    }
    invoke('clipboard_paste', { targetDir: targetDir }).then(function (res) {
      var created = (res && res.created) || [];
      var errors = (res && res.errors) || [];
      if (res && res.is_cut && lastCutPaths.length) {
        removePathsFromState(lastCutPaths);
        lastCutPaths = [];
        allStates().forEach(function (st) { st.cutIds.clear(); });
        refresh(true);
        updatePreview();
      }
      toast('Đã dán ' + created.length + ' file vào ' + targetDir + '.');
      errors.slice(0, 3).forEach(function (e) {
        toast('Không dán được ' + displayPath(e.path || '') + ': ' + (e.message || e), true);
      });
    }).catch(function (err) { toast('Dán thất bại: ' + err, true); });
  }
  function copyPaths() {
    var paths = pathsOf(selectedOrFocusedIds());
    if (!paths.length) { toast('Chưa chọn file nào.', true); return; }
    if (!isTauri) {
      var text = paths.join('\r\n');
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(function () {
          demoToast('Đã copy ' + paths.length + ' đường dẫn mẫu.');
        }).catch(function () { demoToast('Không copy được (trình duyệt chặn).'); });
      } else {
        demoToast('Đã copy (demo) ' + paths.length + ' đường dẫn mẫu.');
      }
      return;
    }
    invoke('copy_paths_text', { paths: paths }).then(function () {
      toast('Đã copy ' + paths.length + ' đường dẫn.');
    }).catch(function (err) { toast('Copy đường dẫn thất bại: ' + err, true); });
  }
  function openFocused(kind) {
    var f = focusedFile();
    if (!f) { toast('Chưa chọn file nào.', true); return; }
    if (!isTauri) {
      demoToast((kind === 'properties' ? 'Properties (demo): ' :
        kind === 'reveal' ? 'Mở trong Explorer (demo): ' : 'Mở file (demo): ') + displayPath(f.path));
      return;
    }
    var cmd = kind === 'properties' ? 'open_properties'
      : kind === 'reveal' ? 'reveal_in_explorer' : 'open_file';
    invoke(cmd, { path: f.path }).catch(function (err) {
      toast('Không thực hiện được: ' + err, true);
    });
  }
  function startRename() {
    var f = focusedFile();
    if (!f) { toast('Chưa chọn file nào để đổi tên.', true); return; }
    renamingId = f.id;
    renameFocusPending = true;
    ensureFocusedVisible();
    renderRows();
  }
  function cancelRename() {
    renamingId = null;
    renderRows();
    els.viewport.focus();
  }
  function saveRename(newName) {
    var f = allFilesById.get(renamingId);
    renamingId = null;
    if (!f) { renderRows(); return; }
    newName = String(newName || '').trim();
    if (!newName || newName === f.name) { renderRows(); els.viewport.focus(); return; }
    if (/[\\/:*?"<>|]/.test(newName)) {
      toast('Tên file chứa ký tự không hợp lệ: \\ / : * ? " < > |', true);
      renderRows();
      return;
    }
    var oldPath = f.path;
    if (!isTauri) {
      applyRename(oldPath, joinPath(f.parent_dir, newName));
      refresh(true);
      updatePreview();
      demoToast('Đã đổi tên file mẫu thành ' + newName + '.');
      els.viewport.focus();
      return;
    }
    invoke('rename_file', { oldPath: oldPath, newName: newName }).then(function (newPath) {
      applyRename(oldPath, newPath || joinPath(parentOf(oldPath), newName));
      refresh(true);
      updatePreview();
      toast('Đã đổi tên thành ' + newName + '.');
      els.viewport.focus();
    }).catch(function (err) {
      toast('Đổi tên thất bại: ' + err, true);
      renderRows();
    });
  }

  /* ================= Hành động chung (phím tắt + context menu) ================= */
  function handleAction(action, event) {
    var st = state();
    switch (action) {
      case 'move-up':
      case 'move-down': {
        var delta = action === 'move-up' ? -1 : 1;
        Sel.move(st, fileIds, delta, { shift: !!(event && event.shiftKey) });
        ensureFocusedVisible();
        renderRows();
        updateStatus();
        updatePreview();
        break;
      }
      case 'select-all':
        Sel.selectAll(st, fileIds);
        renderRows(); updateStatus();
        break;
      case 'copy': clipboardSet(false); break;
      case 'cut': clipboardSet(true); break;
      case 'paste': paste(); break;
      case 'copy-paths': copyPaths(); break;
      case 'delete': requestDelete(effectiveDeleteIds(), false); break;
      case 'delete-permanent': requestDelete(effectiveDeleteIds(), true); break;
      case 'rename': startRename(); break;
      case 'open': openFocused('open'); break;
      case 'reveal': openFocused('reveal'); break;
      case 'properties': openFocused('properties'); break;
      case 'toggle-check': {
        var f = focusedFile();
        if (f) {
          Sel.toggleChecked(st, f.id);
          renderRows(); updateStatus();
        }
        break;
      }
      case 'escape':
        if (st.cutIds.size > 0) {
          st.cutIds.clear();
          lastCutPaths = [];
          renderRows();
          toast('Đã hủy cắt.');
        } else if (!els.contextMenu.hidden) {
          hideContextMenu();
        } else if (!els.modalOverlay.hidden) {
          closeModal();
        } else {
          Sel.clearSelection(st);
          renderRows(); updateStatus(); updatePreview();
        }
        break;
    }
  }
  function hideContextMenu() { els.contextMenu.hidden = true; }
  function showContextMenu(x, y) {
    var menu = els.contextMenu;
    menu.hidden = false;
    var w = menu.offsetWidth;
    var h = menu.offsetHeight;
    menu.style.left = Math.min(x, window.innerWidth - w - 8) + 'px';
    menu.style.top = Math.min(y, window.innerHeight - h - 8) + 'px';
  }

  /* ================= Cấu hình quét ================= */
  function sizeToBytes(value, unit) {
    var n = parseFloat(value);
    if (isNaN(n) || n <= 0) return 0;
    var mult = { KB: 1024, MB: 1024 * 1024, GB: 1024 * 1024 * 1024 }[unit] || 1024;
    return Math.round(n * mult);
  }
  function buildConfig() {
    var type = els.fileType.value;
    var threads = parseInt(els.threadCount.value, 10);
    return {
      include_dirs: includeDirs.slice(),
      exclude_dirs: excludeDirs.slice(),
      min_size_bytes: sizeToBytes(els.minSize.value, els.minUnit.value),
      max_size_bytes: els.maxSize.value === ''
        ? null : sizeToBytes(els.maxSize.value, els.maxUnit.value),
      extensions: type === 'all' ? [] : (EXT_CATS[type] || []).slice(),
      exclude_extensions: Fmt.parseExcludeExtensions(els.excludeExt.value),
      /* Tắt tùy chọn = gửi danh sách trống, quét toàn bộ kể cả node_modules. */
      exclude_dir_names: els.skipLibraryDirs.checked
        ? Fmt.parseExcludeDirNames(els.excludeDirNames.value) : [],
      skip_hidden: els.skipHidden.checked,
      skip_system: els.skipSystem.checked,
      use_cache: els.useCache.checked,
      thread_count: isNaN(threads) || threads < 1
        ? Math.min(16, Math.max(1, navigator.hardwareConcurrency || 4))
        : Math.min(64, threads)
    };
  }
  function buildSensitive() {
    var mb = parseFloat(els.sensMaxMb.value);
    if (isNaN(mb) || mb <= 0) mb = 10;
    return {
      enabled: els.sensEnabled.checked,
      detect_password: els.sensPassword.checked,
      detect_email: els.sensEmail.checked,
      detect_phone: els.sensPhone.checked,
      detect_api_key: els.sensApiKey.checked,
      detect_private_key: els.sensPrivateKey.checked,
      detect_db_connection: els.sensDb.checked,
      detect_jwt: els.sensJwt.checked,
      max_file_size_bytes: Math.round(mb * 1024 * 1024)
    };
  }
  function updateLibraryConfigUI() {
    var on = els.skipLibraryDirs.checked;
    els.excludeDirNames.disabled = !on;
    els.btnResetExcludeDirs.disabled = !on;
  }
  function updateSensitiveConfigUI() {
    var on = els.sensEnabled.checked;
    [els.sensPassword, els.sensEmail, els.sensPhone, els.sensApiKey,
      els.sensPrivateKey, els.sensDb, els.sensJwt, els.sensMaxMb].forEach(function (el) {
      el.disabled = !on;
    });
    updateScanUI();
  }
  function updateScanUI() {
    els.btnScan.disabled = scanning !== null;
    els.btnScanSensitive.disabled = scanning !== null || !els.sensEnabled.checked;
    els.btnScanLibrary.disabled = scanning !== null;
    els.btnScanDisk.disabled = scanning !== null;
    els.btnScanSimilar.disabled = scanning !== null;
    els.btnCompare.disabled = scanning !== null;
    els.btnHardlink.disabled = view !== 'dup' || scanning !== null;
    els.btnPause.disabled = scanning === null;
    els.btnPause.textContent = paused ? 'Tiếp tục' : 'Tạm dừng';
    els.btnCancel.disabled = scanning === null;
    els.btnPause.style.display = scanning === null ? 'none' : '';
    els.btnCancel.style.display = scanning === null ? 'none' : '';
  }
  /* Cập nhật trạng thái tối đa ~10 lần/giây để quét hàng trăm nghìn file
     không render lại liên tục; finished/error/bắt đầu cập nhật ngay. */
  var progressTimer = null;
  var pendingProgress = null;
  var lastProgressAt = 0;
  function applyProgress(pct, text, path) {
    lastProgressAt = Date.now();
    if (pct == null) {
      els.progressBar.classList.add('indeterminate');
    } else {
      els.progressBar.classList.remove('indeterminate');
      els.progressBar.style.width = Math.max(0, Math.min(100, pct)) + '%';
    }
    if (text != null) els.scanStats.textContent = text;
    var shownPath = path ? Fmt.shortenPathMiddle(path, 72) : '';
    els.scanPath.textContent = shownPath ? '· ' + shownPath : '';
    els.scanStatus.title = (text || '') + (path ? ' · ' + displayPath(path) : '');
  }
  function setProgress(pct, text, path, immediate) {
    if (immediate) {
      if (progressTimer) { clearTimeout(progressTimer); progressTimer = null; }
      pendingProgress = null;
      applyProgress(pct, text, path);
      return;
    }
    pendingProgress = { pct: pct, text: text, path: path };
    var wait = 100 - (Date.now() - lastProgressAt);
    if (wait <= 0) {
      pendingProgress = null;
      applyProgress(pct, text, path);
    } else if (!progressTimer) {
      progressTimer = setTimeout(function () {
        progressTimer = null;
        if (pendingProgress) {
          var p = pendingProgress;
          pendingProgress = null;
          applyProgress(p.pct, p.text, p.path);
        }
      }, wait);
    }
  }
  var PHASE_LABELS = {
    walking: 'Đang duyệt thư mục', scanning: 'Đang duyệt thư mục',
    filtering: 'Đang lọc theo dung lượng', grouping: 'Đang gom nhóm',
    partial_hash: 'Đang băm một phần', hashing: 'Đang băm file',
    full_hash: 'Đang băm toàn bộ', checking: 'Đang kiểm tra nội dung',
    reading: 'Đang đọc file', sizing: 'Đang đo dung lượng',
    done: 'Hoàn tất', finished: 'Hoàn tất',
    cancelled: 'Đã hủy', paused: 'Đang tạm dừng'
  };
  function phaseLabel(phase) {
    return PHASE_LABELS[phase] || phase || 'Đang quét';
  }

  /* ================= Quét ================= */
  function beginScan(kind) {
    scanning = kind;
    paused = false;
    skippedCount = 0;
    if (kind === 'dup') {
      groups = [];
      dupState = Sel.createState();
      view = 'dup';
    } else if (kind === 'sensitive') {
      findings = [];
      rebuildFindingsIndex();
      sensState = Sel.createState();
      view = 'sensitive';
    } else if (kind === 'library') {
      libraryEntries = [];
      libState = Sel.createState();
      view = 'library';
    } else if (kind === 'disk') {
      diskEntries = [];
      diskState = Sel.createState();
      view = 'disk';
    } else if (kind === 'similar') {
      similarGroups = [];
      similarState = Sel.createState();
      view = 'similar';
    } else {
      compareEntries = [];
      compareState = Sel.createState();
      view = 'compare';
    }
    refresh(false);
    updatePreview();
    updateScanUI();
    setProgress(null, scanKindLabel(kind) + ': đang bắt đầu…', null, true);
  }
  function scanKindLabel(kind) {
    return kind === 'dup' ? 'Quét file trùng'
      : kind === 'sensitive' ? 'Quét nhạy cảm'
      : kind === 'library' ? 'Quét thư viện ngốn đĩa'
      : kind === 'disk' ? 'Quét dọn đĩa'
      : kind === 'similar' ? 'Quét ảnh gần giống' : 'So sánh A/B';
  }
  function finishScan(kind, summaryText) {
    scanning = null;
    paused = false;
    if (demoTimer) { clearInterval(demoTimer); demoTimer = null; }
    updateScanUI();
    setProgress(100, summaryText + noteSessionComparison(), null, true);
    refresh(true);
    updatePreview();
  }
  function buildDiskOptions() {
    var mb = parseFloat(els.diskLargeMb.value);
    if (isNaN(mb) || mb <= 0) mb = 500;
    var months = parseInt(els.diskOldMonths.value, 10) || 0;
    return {
      large_min_bytes: Math.round(mb * 1024 * 1024),
      old_before_ms: months > 0 ? Date.now() - months * 30.44 * 86400000 : 0
    };
  }
  function buildSimilarOptions() {
    var threshold = parseInt(els.similarThreshold.value, 10);
    if (isNaN(threshold)) threshold = 10;
    return { threshold: Math.max(0, Math.min(32, threshold)), max_images: 0 };
  }
  function startScan(kind) {
    if (scanning) return;
    if (kind === 'sensitive' && !els.sensEnabled.checked) {
      toast('Tính năng đánh dấu file nhạy cảm đang tắt — bật công tắc trước đã.', true);
      return;
    }
    if (kind === 'compare' &&
        (!els.compareDirA.value.trim() || !els.compareDirB.value.trim())) {
      toast('Hãy chọn cả thư mục A và thư mục B để so sánh.', true);
      return;
    }
    if (isTauri && kind !== 'compare' && includeDirs.length === 0) {
      toast('Hãy thêm ít nhất một thư mục để quét.', true);
      return;
    }
    beginScan(kind);
    if (!isTauri) { simulateDemoScan(kind); return; }
    rememberRecentDirs(includeDirs);
    var config = buildConfig();
    var promise = kind === 'dup'
      ? invoke('start_scan', { config: config })
      : kind === 'sensitive'
        ? invoke('start_sensitive_scan', { config: config, sensitive: buildSensitive() })
        : kind === 'library'
          ? invoke('start_library_scan', { config: config })
          : kind === 'disk'
            ? invoke('start_disk_scan', { config: config, options: buildDiskOptions() })
            : kind === 'similar'
              ? invoke('start_similar_scan', {
                  config: config, options: buildSimilarOptions()
                })
              : invoke('start_compare', {
                  config: config,
                  dirA: els.compareDirA.value.trim(),
                  dirB: els.compareDirB.value.trim()
                });
    promise.catch(function (err) {
      finishScan(kind, 'Quét thất bại: ' + err);
      toast('Không bắt đầu được lượt quét: ' + err, true);
    });
  }
  function simulateDemoScan(kind) {
    demoStep = 0;
    var totalSteps = 10;
    var label = scanKindLabel(kind) + ' (demo)';
    if (demoTimer) clearInterval(demoTimer);
    demoTimer = setInterval(function () {
      if (paused) return;
      demoStep++;
      var pct = demoStep / totalSteps * 100;
      if (kind === 'dup') {
        var phases = ['Đang duyệt thư mục', 'Đang lọc theo dung lượng',
          'Đang băm một phần', 'Đang băm toàn bộ', 'Đang gom nhóm'];
        setProgress(pct, label + ': ' + phases[Math.min(phases.length - 1, Math.floor(demoStep / 2))] +
          '… đã duyệt ' + (demoStep * 137) + ' file mẫu');
      } else if (kind === 'library') {
        setProgress(pct, label + ': Đang đo dung lượng thư viện… đã thấy ' +
          Math.min(7, Math.floor(demoStep / 2)) + ' thư mục mẫu');
      } else if (kind === 'disk') {
        setProgress(pct, label + ': Đang duyệt file… đã thấy ' +
          Math.min(6, Math.floor(demoStep / 2)) + ' mục mẫu');
      } else if (kind === 'similar') {
        setProgress(pct, label + ': Đang giải mã ảnh và tính dHash… đã thấy ' +
          Math.min(2, Math.floor(demoStep / 4)) + ' nhóm mẫu');
      } else if (kind === 'compare') {
        setProgress(pct, label + ': Đang băm nội dung A/B… đã thấy ' +
          Math.min(4, Math.floor(demoStep / 2)) + ' mục mẫu');
      } else {
        setProgress(pct, label + ': Đang kiểm tra nội dung… đã kiểm tra ' +
          fmtNum(demoStep * 42) + ' file mẫu, tìm thấy ' +
          Math.min(4, Math.floor(demoStep / 3)) + ' file nhạy cảm mẫu');
      }
      if (demoStep >= totalSteps) {
        clearInterval(demoTimer);
        demoTimer = null;
        if (kind === 'dup') {
          groups = demoGroups();
          skippedCount = 2;
          var totalFiles = groups.reduce(function (s, g) { return s + g.files.length; }, 0);
          finishScan(kind, 'Quét file trùng (demo) xong: ' + groups.length + ' nhóm, ' +
            totalFiles + ' file mẫu. Đây là dữ liệu mẫu, không phải file thật.');
          toast('[Demo] Đã nạp ' + groups.length + ' nhóm file trùng mẫu.');
        } else if (kind === 'disk') {
          diskEntries = demoDisk();
          finishScan(kind, 'Quét dọn đĩa (demo) xong: ' + diskEntries.length +
            ' mục mẫu (file lớn/cũ/0 byte/thư mục rỗng/shortcut hỏng).');
          toast('[Demo] Đã nạp ' + diskEntries.length + ' mục dọn đĩa mẫu.');
        } else if (kind === 'similar') {
          similarGroups = demoSimilar();
          finishScan(kind, 'Quét ảnh gần giống (demo) xong: ' + similarGroups.length +
            ' nhóm ảnh mẫu. Ảnh gần giống không phải trùng hệt.');
          toast('[Demo] Đã nạp ' + similarGroups.length + ' nhóm ảnh gần giống mẫu.');
        } else if (kind === 'compare') {
          compareEntries = demoCompare();
          finishScan(kind, 'So sánh A/B (demo) xong: 2 file A đã có ở B, ' +
            '1 chỉ có ở A, 1 chỉ có ở B (dữ liệu mẫu).');
          toast('[Demo] Đã nạp kết quả so sánh A/B mẫu.');
        } else if (kind === 'library') {
          libraryEntries = demoLibrary();
          var totals = Tools.libraryTotals(libraryEntries);
          finishScan(kind, 'Quét thư viện (demo) xong: ' + libraryEntries.length +
            ' thư mục, tổng ' + fmtBytes(totals.totalBytes) + ' (' +
            fmtNum(totals.totalFiles) + ' file mẫu). Đây là dữ liệu mẫu.');
          toast('[Demo] Đã nạp ' + libraryEntries.length + ' thư mục thư viện mẫu.');
        } else {
          findings = demoFindings();
          rebuildFindingsIndex();
          skippedCount = 1;
          finishScan(kind, 'Quét nhạy cảm (demo) xong: ' + findings.length +
            ' file nhạy cảm mẫu (đã che). Đây là dữ liệu mẫu, không phải file thật.');
          toast('[Demo] Đã nạp ' + findings.length + ' file nhạy cảm mẫu (đã che).');
        }
      }
    }, 180);
  }
  function pauseResume() {
    if (!scanning) return;
    if (!isTauri) {
      paused = !paused;
      updateScanUI();
      setProgress(null, scanKindLabel(scanning) + ' (demo): ' +
        (paused ? 'đang tạm dừng.' : 'tiếp tục…'), null, true);
      return;
    }
    var cmd = paused ? 'resume_scan' : 'pause_scan';
    invoke(cmd).then(function () {
      paused = !paused;
      updateScanUI();
    }).catch(function (err) { toast('Không thực hiện được: ' + err, true); });
  }
  function cancelScan() {
    if (!scanning) return;
    if (!isTauri) {
      var kind = scanning;
      finishScan(kind, scanKindLabel(kind) + ' (demo): đã hủy bởi người dùng.');
      toast('[Demo] Đã hủy lượt quét mẫu.');
      return;
    }
    invoke('cancel_scan').catch(function (err) {
      toast('Hủy quét thất bại: ' + err, true);
    });
  }

  /* Kiểm tra Git cho file nhạy cảm (chỉ đọc). Không có git thì nhãn
     "Không kiểm tra được Git", không báo lỗi chặn luồng. */
  function checkGitForFindings() {
    if (!isTauri || !findings.length) return;
    var paths = findings.map(function (f) { return f.path; });
    invoke('git_check_files', { paths: paths }).then(function (statuses) {
      var byPath = new Map();
      (statuses || []).forEach(function (s) { byPath.set(s.path, s); });
      var tracked = 0;
      findings.forEach(function (f) {
        var s = byPath.get(f.path);
        if (s) {
          f.git_status = s.status;
          f.git_root = s.repo_root;
          f.git_relative = s.relative_path;
          if (s.status === 'tracked') tracked++;
        }
      });
      refresh(true);
      updatePreview();
      if (tracked > 0) {
        toast('⚠ Có ' + tracked + ' file nhạy cảm đang bị Git theo dõi — ' +
          'cân nhắc gỡ khỏi repo và đổi mật khẩu/token đã lộ.', true);
      }
    }).catch(function () { /* git không khả dụng: giữ nguyên, không chặn */ });
  }

  /* ================= Sự kiện Tauri ================= */
  function registerTauriEvents() {
    listen('scan:progress', function (event) {
      var p = event.payload || {};
      skippedCount = p.skipped_files_count || 0;
      var pct = p.candidate_files > 0
        ? (p.hashed_files || 0) / p.candidate_files * 100 : null;
      setProgress(pct,
        'Quét file trùng: ' + phaseLabel(p.phase) +
        ' · đã duyệt ' + fmtNum(p.scanned_files || 0) + ' file' +
        ' · ứng viên ' + fmtNum(p.candidate_files || 0) +
        ' · đã băm ' + fmtNum(p.hashed_files || 0) +
        ' · ' + fmtNum(p.duplicate_groups_count || 0) + ' nhóm trùng' +
        ' · tiết kiệm ' + fmtBytes(p.reclaimable_bytes) +
        (p.skipped_excluded_extension
          ? ' · bỏ qua loại trừ ' + fmtNum(p.skipped_excluded_extension) : '') +
        (p.skipped_excluded_dir
          ? ' · bỏ qua ' + fmtNum(p.skipped_excluded_dir) + ' thư mục thư viện' : ''),
        p.current_path || null);
      updateStatus();
    });
    listen('scan:group_found', function (event) {
      groups.push(normalizeGroup(event.payload));
      scheduleRender();
    });
    listen('scan:finished', function (event) {
      var p = event.payload || {};
      skippedCount = p.skipped_files_count || 0;
      finishScan('dup',
        'Quét file trùng ' + (p.cancelled ? 'đã hủy' : 'xong') +
        ' trong ' + fmtDuration(p.total_time_ms) +
        ': duyệt ' + fmtNum(p.scanned_files || 0) + ' file, ' +
        fmtNum(p.duplicate_groups_count || 0) + ' nhóm trùng (' +
        fmtNum(p.total_files_in_groups || 0) + ' file), tiết kiệm ' +
        fmtBytes(p.total_reclaimable_bytes) +
        (p.skipped_excluded_extension
          ? ', bỏ qua loại trừ định dạng ' + fmtNum(p.skipped_excluded_extension) : '') +
        (p.skipped_excluded_dir
          ? ', bỏ qua ' + fmtNum(p.skipped_excluded_dir) + ' thư mục thư viện' : '') +
        ', bỏ qua (lỗi) ' + fmtNum(p.skipped_files_count || 0) + '.');
      if ((p.skipped_samples || []).length) {
        els.scanStatus.title = p.skipped_samples.map(function (s) {
          return displayPath(s.path) + ' — ' + s.reason;
        }).join('\n');
      }
    });
    listen('scan:error', function (event) {
      toast('Quét file trùng lỗi: ' + event.payload, true);
    });
    listen('sensitive:error', function (event) {
      toast('Quét nhạy cảm lỗi: ' + event.payload, true);
    });
    listen('sensitive:progress', function (event) {
      var p = event.payload || {};
      skippedCount = p.skipped_files_count || 0;
      var pct = p.scanned_files > 0
        ? (p.checked_files || 0) / p.scanned_files * 100 : null;
      setProgress(pct,
        'Quét nhạy cảm: ' + phaseLabel(p.phase) +
        ' · đã duyệt ' + fmtNum(p.scanned_files || 0) + ' file' +
        ' · đã kiểm tra ' + fmtNum(p.checked_files || 0) +
        ' · tìm thấy ' + fmtNum(p.found_files || 0) + ' file nhạy cảm' +
        ' · bỏ qua quá lớn ' + fmtNum(p.skipped_too_large || 0) +
        ' · nhị phân ' + fmtNum(p.skipped_binary || 0) +
        (p.skipped_excluded_extension
          ? ' · bỏ qua loại trừ ' + fmtNum(p.skipped_excluded_extension) : '') +
        (p.skipped_excluded_dir
          ? ' · bỏ qua ' + fmtNum(p.skipped_excluded_dir) + ' thư mục thư viện' : ''),
        p.current_path || null);
      updateStatus();
    });
    listen('sensitive:found', function (event) {
      var f = normalizeFinding(event.payload);
      findings.push(f);
      findingsByPath.set(f.path, f);
      scheduleRender();
    });
    listen('sensitive:finished', function (event) {
      var p = event.payload || {};
      skippedCount = p.skipped_files_count || 0;
      finishScan('sensitive',
        'Quét nhạy cảm ' + (p.cancelled ? 'đã hủy' : 'xong') +
        ' trong ' + fmtDuration(p.total_time_ms) +
        ': duyệt ' + fmtNum(p.scanned_files || 0) + ' file, kiểm tra ' +
        fmtNum(p.checked_files || 0) + ', tìm thấy ' + fmtNum(p.found_files || 0) +
        ' file nhạy cảm, bỏ qua quá lớn ' + fmtNum(p.skipped_too_large || 0) +
        ', nhị phân ' + fmtNum(p.skipped_binary || 0) +
        (p.skipped_excluded_extension
          ? ', bỏ qua loại trừ định dạng ' + fmtNum(p.skipped_excluded_extension) : '') +
        (p.skipped_excluded_dir
          ? ', bỏ qua ' + fmtNum(p.skipped_excluded_dir) + ' thư mục thư viện' : '') +
        ', lỗi ' + fmtNum(p.skipped_files_count || 0) + '.');
      if ((p.skipped_samples || []).length) {
        els.scanStatus.title = p.skipped_samples.map(function (s) {
          return displayPath(s.path) + ' — ' + s.reason;
        }).join('\n');
      }
      checkGitForFindings();
    });
    listen('library:progress', function (event) {
      var p = event.payload || {};
      setProgress(null,
        'Quét thư viện ngốn đĩa: ' + phaseLabel(p.phase) +
        ' · đã duyệt ' + fmtNum(p.scanned_dirs || 0) + ' thư mục' +
        ' · thấy ' + fmtNum(p.found_dirs || 0) + ' thư mục thư viện' +
        ' · tổng ' + fmtBytes(p.total_bytes),
        p.current_path || null);
      updateStatus();
    });
    listen('library:found', function (event) {
      var entry = normalizeFile(event.payload);
      entry._isDir = true;
      libraryEntries.push(entry);
      libraryEntries.sort(function (a, b) { return (b.size || 0) - (a.size || 0); });
      scheduleRender();
    });
    listen('library:finished', function (event) {
      var p = event.payload || {};
      skippedCount = p.skipped_files_count || 0;
      libraryEntries.sort(function (a, b) { return (b.size || 0) - (a.size || 0); });
      var totals = Tools.libraryTotals(libraryEntries);
      var kindText = totals.kinds.slice(0, 4).map(function (k) {
        return k.kind + ' ' + fmtBytes(k.bytes);
      }).join(' · ');
      finishScan('library',
        'Quét thư viện ' + (p.cancelled ? 'đã hủy' : 'xong') +
        ' trong ' + fmtDuration(p.total_time_ms) + ': ' +
        fmtNum(p.found_dirs || 0) + ' thư mục, tổng ' + fmtBytes(p.total_bytes) +
        ' (' + fmtNum(p.total_files || 0) + ' file)' +
        (kindText ? ' · ' + kindText : '') + '.');
    });
    listen('library:error', function (event) {
      toast('Quét thư viện lỗi: ' + event.payload, true);
    });
    listen('disk:progress', function (event) {
      var p = event.payload || {};
      setProgress(null,
        'Quét dọn đĩa: đã duyệt ' + fmtNum(p.scanned_files || 0) + ' file' +
        ' · thấy ' + fmtNum(p.found_items || 0) + ' mục' +
        ' · tổng ' + fmtBytes(p.total_bytes),
        p.current_path || null);
      updateStatus();
    });
    listen('disk:found', function (event) {
      var entry = normalizeFile(event.payload);
      entry._isDir = (entry.kinds || []).indexOf('empty_dir') >= 0;
      diskEntries.push(entry);
      scheduleRender();
    });
    listen('disk:finished', function (event) {
      var p = event.payload || {};
      skippedCount = p.skipped_files_count || 0;
      diskEntries.sort(function (a, b) { return (b.size || 0) - (a.size || 0); });
      var counts = {};
      diskEntries.forEach(function (e) {
        (e.kinds || [e.kind]).forEach(function (kind) {
          counts[kind] = (counts[kind] || 0) + 1;
        });
      });
      var parts = Object.keys(DISK_KIND_LABELS).filter(function (kind) {
        return counts[kind];
      }).map(function (kind) {
        return DISK_KIND_LABELS[kind] + ' ' + fmtNum(counts[kind]);
      });
      finishScan('disk',
        'Quét dọn đĩa ' + (p.cancelled ? 'đã hủy' : 'xong') +
        ' trong ' + fmtDuration(p.total_time_ms) + ': duyệt ' +
        fmtNum(p.scanned_files || 0) + ' file, thấy ' +
        fmtNum(p.found_items || 0) + ' mục (' + fmtBytes(p.total_bytes) + ')' +
        (parts.length ? ' · ' + parts.join(' · ') : '') +
        (p.truncated ? ' · đã chạm giới hạn kết quả' : '') + '.');
    });
    listen('disk:error', function (event) {
      toast('Quét dọn đĩa lỗi: ' + event.payload, true);
    });
    listen('similar:progress', function (event) {
      var p = event.payload || {};
      skippedCount = p.skipped_files_count || 0;
      setProgress(null,
        'Quét ảnh gần giống: ' + phaseLabel(p.phase) +
        ' · đã duyệt ' + fmtNum(p.scanned_files || 0) + ' file' +
        ' · đã giải mã ' + fmtNum(p.decoded_images || 0) + ' ảnh',
        p.current_path || null);
      updateStatus();
    });
    listen('similar:group_found', function (event) {
      similarGroups.push(normalizeSimilarGroup(event.payload));
      scheduleRender();
    });
    listen('similar:finished', function (event) {
      var p = event.payload || {};
      skippedCount = p.skipped_files_count || 0;
      finishScan('similar',
        'Quét ảnh gần giống ' + (p.cancelled ? 'đã hủy' : 'xong') +
        ' trong ' + fmtDuration(p.total_time_ms) + ': duyệt ' +
        fmtNum(p.scanned_files || 0) + ' file, giải mã ' +
        fmtNum(p.decoded_images || 0) + ' ảnh, ' +
        fmtNum(p.found_groups || 0) + ' nhóm (' +
        fmtNum(p.grouped_images || 0) + ' ảnh)' +
        (p.truncated ? ' · đã chạm giới hạn số ảnh' : '') +
        '. Ảnh gần giống không phải trùng hệt — xem preview trước khi xóa.');
    });
    listen('similar:error', function (event) {
      toast('Quét ảnh gần giống lỗi: ' + event.payload, true);
    });
    listen('compare:progress', function (event) {
      var p = event.payload || {};
      setProgress(null,
        'So sánh A/B: ' + phaseLabel(p.phase) +
        ' · A ' + fmtNum(p.scanned_a || 0) + ' file' +
        ' · B ' + fmtNum(p.scanned_b || 0) + ' file' +
        ' · đã băm ' + fmtNum(p.hashed_files || 0),
        p.current_path || null);
      updateStatus();
    });
    listen('compare:found', function (event) {
      compareEntries.push(normalizeFile(event.payload));
      scheduleRender();
    });
    listen('compare:finished', function (event) {
      var p = event.payload || {};
      skippedCount = p.skipped_files_count || 0;
      var rank = { duplicate_in_b: 0, only_a: 1, only_b: 2 };
      compareEntries.sort(function (a, b) {
        return (rank[a.status] - rank[b.status]) ||
          ((b.size || 0) - (a.size || 0));
      });
      finishScan('compare',
        'So sánh A/B ' + (p.cancelled ? 'đã hủy' : 'xong') +
        ' trong ' + fmtDuration(p.total_time_ms) + ': A ' +
        fmtNum(p.scanned_a || 0) + ' file, B ' + fmtNum(p.scanned_b || 0) +
        ' file · ' + fmtNum(p.duplicate_in_b || 0) + ' file A đã có ở B (' +
        fmtBytes(p.duplicate_bytes) + ') · ' + fmtNum(p.only_a || 0) +
        ' chỉ có ở A · ' + fmtNum(p.only_b || 0) + ' chỉ có ở B' +
        (p.truncated ? ' · đã chạm giới hạn kết quả' : '') + '.');
    });
    listen('compare:error', function (event) {
      toast('So sánh A/B lỗi: ' + event.payload, true);
    });
    /* Kéo-thả thư mục (Tauri) */
    try {
      var webview = T.webview && T.webview.getCurrentWebview
        ? T.webview.getCurrentWebview() : null;
      if (webview && webview.onDragDropEvent) {
        webview.onDragDropEvent(function (event) {
          var payload = event.payload || {};
          if (payload.type === 'over' || payload.type === 'enter') {
            document.body.classList.add('drag-over');
          } else if (payload.type === 'leave') {
            document.body.classList.remove('drag-over');
          } else if (payload.type === 'drop') {
            document.body.classList.remove('drag-over');
            (payload.paths || []).forEach(function (p) { addIncludeDir(p); });
            if ((payload.paths || []).length) {
              toast('Đã thêm ' + payload.paths.length + ' mục kéo-thả vào danh sách quét.');
            }
          }
        });
      }
    } catch (e) { /* drag-drop không khả dụng */ }
  }

  /* ================= Chips thư mục ================= */
  function renderChips() {
    function chipHtml(dir, kind, i) {
      return '<span class="chip"><span class="chip-text" title="' + esc(displayPath(dir)) + '">' +
        esc(displayPath(dir)) + '</span><button type="button" data-chip-kind="' + kind +
        '" data-chip-index="' + i + '" aria-label="Xóa ' + esc(displayPath(dir)) + '">×</button></span>';
    }
    els.includeChips.innerHTML = includeDirs.map(function (d, i) {
      return chipHtml(d, 'include', i);
    }).join('');
    els.excludeChips.innerHTML = excludeDirs.map(function (d, i) {
      return chipHtml(d, 'exclude', i);
    }).join('');
    els.includeEmpty.style.display = includeDirs.length ? 'none' : '';
  }
  function addIncludeDir(dir) {
    if (dir && includeDirs.indexOf(dir) < 0) {
      includeDirs.push(dir);
      renderChips();
      rememberRecentDirs([dir]);
    }
  }
  function addExcludeDir(dir) {
    if (dir && excludeDirs.indexOf(dir) < 0) {
      excludeDirs.push(dir);
      renderChips();
    }
  }
  var DEMO_INCLUDE = ['D:\\Tài liệu mẫu', 'D:\\Ảnh gia đình', 'E:\\Sao lưu mẫu'];
  var DEMO_EXCLUDE = ['D:\\Tài liệu mẫu\\Không quét', 'C:\\Windows\\Temp'];
  function pickFolders(kind) {
    if (!isTauri) {
      var pool = kind === 'include' ? DEMO_INCLUDE : DEMO_EXCLUDE;
      var dir = pool[demoFolderIdx % pool.length];
      demoFolderIdx++;
      if (kind === 'include') addIncludeDir(dir); else addExcludeDir(dir);
      demoToast('Đã thêm thư mục mẫu ' + dir + '.');
      return;
    }
    invoke('pick_folders').then(function (dirs) {
      (dirs || []).forEach(function (d) {
        if (kind === 'include') addIncludeDir(d); else addExcludeDir(d);
      });
    }).catch(function (err) { toast('Không mở được hộp chọn thư mục: ' + err, true); });
  }

  /* ================= Thay file trùng bằng hardlink ================= */
  function requestHardlink() {
    if (view !== 'dup') {
      toast('Hardlink chỉ áp dụng ở tab File trùng.', true);
      return;
    }
    var checked = dupState.checkedIds;
    if (!checked.size) {
      toast('Tick ô xóa cho các file trùng muốn thay bằng hardlink trước. ' +
        'File không tick đầu tiên trong mỗi nhóm là file giữ lại.', true);
      return;
    }
    var pairs = [];
    var keepers = [];
    var fullyChecked = 0;
    var sensitiveChecked = 0;
    groups.forEach(function (g) {
      var keeper = g.files.find(function (f) { return !checked.has(f.id); });
      var targets = g.files.filter(function (f) { return checked.has(f.id); });
      if (!targets.length) return;
      if (!keeper) { fullyChecked++; return; }
      keepers.push(keeper);
      targets.forEach(function (f) {
        pairs.push({ keep_path: keeper.path, replace_path: f.path, size: f.size });
        if (findingsByPath.has(f.path)) sensitiveChecked++;
      });
    });
    if (!pairs.length) {
      toast('Mỗi nhóm cần ít nhất một file KHÔNG tick để làm file giữ lại.', true);
      return;
    }
    var saved = pairs.reduce(function (n, pair) { return n + (Number(pair.size) || 0); }, 0);
    askConfirm('Thay bằng hardlink?',
      '<p>Thay <b>' + fmtNum(pairs.length) + ' file</b> đã tick bằng hardlink tới ' +
      fmtNum(keepers.length) + ' file giữ lại, tiết kiệm khoảng <b>' +
      esc(fmtBytes(saved)) + '</b>. Đường dẫn các file vẫn còn nguyên.</p>' +
      (fullyChecked
        ? '<p class="alert-warn" style="border-radius:8px;padding:8px 10px">⚠ ' +
          fmtNum(fullyChecked) + ' nhóm bị tick toàn bộ nên bị bỏ qua (không có file giữ lại).</p>'
        : '') +
      (sensitiveChecked
        ? '<p class="alert-warn" style="border-radius:8px;padding:8px 10px">⚠ Có ' +
          fmtNum(sensitiveChecked) + ' file nhạy cảm trong danh sách thay.</p>'
        : '') +
      '<p><b>Lưu ý:</b> chỉ dùng được khi hai file cùng một ổ NTFS. Sau khi thay, ' +
      'sửa nội dung ở một đường dẫn sẽ thấy thay đổi ở đường dẫn còn lại, và ' +
      'ngày sửa/thuộc tính theo file giữ lại. Chương trình băm lại toàn bộ để ' +
      'chứng minh giống hệt trước khi thay; tạo hardlink tạm rồi đổi tên đè lên, ' +
      'lỗi giữa chừng thì file gốc vẫn nguyên vẹn.</p>',
      'Thay bằng hardlink',
      function () {
        if (!isTauri) {
          var replacedPaths = new Set(pairs.map(function (pair) { return pair.replace_path; }));
          groups.forEach(function (g) {
            g.files.forEach(function (f) {
              if (replacedPaths.has(f.path)) f._hardlinked = true;
            });
          });
          dupState.checkedIds.clear();
          refresh(true);
          demoToast('Đã thay (demo) ' + pairs.length + ' file bằng hardlink, ' +
            'tiết kiệm ' + fmtBytes(saved) + '.');
          return;
        }
        invoke('replace_hardlinks', {
          pairs: pairs.map(function (pair) {
            return { keep_path: pair.keep_path, replace_path: pair.replace_path };
          })
        }).then(function (res) {
          var replacedPaths = new Set((res && res.replaced) || []);
          groups.forEach(function (g) {
            g.files.forEach(function (f) {
              if (replacedPaths.has(f.path)) {
                f._hardlinked = true;
                dupState.checkedIds.delete(f.id);
              }
            });
          });
          refresh(true);
          updatePreview();
          var errors = (res && res.errors) || [];
          toast('Đã thay ' + replacedPaths.size + ' file bằng hardlink, tiết kiệm ' +
            fmtBytes(res ? res.saved_bytes : 0) +
            (errors.length ? '. ' + errors.length + ' file lỗi: ' +
              errors.slice(0, 2).map(function (e) {
                return displayPath(e.path) + ' — ' + e.message;
              }).join('; ') : '.'),
            errors.length > 0);
        }).catch(function (err) {
          toast('Thay hardlink thất bại: ' + err, true);
        });
      },
      pairs.map(function (pair) {
        return {
          path: pair.replace_path, name: nameOf(pair.replace_path),
          size: pair.size,
          note: '→ hardlink tới ' + displayPath(pair.keep_path)
        };
      }));
  }

  /* ================= Xuất báo cáo + phiên quét ================= */
  function currentSessionData() {
    return {
      app: 'duplicate-file-cleaner',
      session_version: 1,
      saved_at: new Date().toISOString(),
      includeDirs: includeDirs.slice(),
      excludeDirs: excludeDirs.slice(),
      config: captureProfileConfig(),
      groups: groups,
      findings: findings,
      library: libraryEntries,
      disk: diskEntries,
      similar: similarGroups,
      compare: compareEntries,
      compareDirA: els.compareDirA.value,
      compareDirB: els.compareDirB.value
    };
  }
  function reportRowsForView() {
    if (view === 'dup') {
      var rows = [];
      displayedGroups().forEach(function (g, gi) {
        g.files.forEach(function (f) {
          rows.push([gi + 1, f.name, displayPath(f.path), f.size,
            fmtBytes(f.size), fmtDate(f.modified_ms),
            findingsByPath.has(f.path) ? 'Nhạy cảm' : '']);
        });
      });
      return {
        title: 'Báo cáo file trùng',
        headers: ['Nhóm', 'Tên file', 'Đường dẫn', 'Dung lượng (byte)',
          'Dung lượng', 'Ngày sửa', 'Cảnh báo'],
        rows: rows
      };
    }
    if (view === 'sensitive') {
      return {
        title: 'Báo cáo file nhạy cảm (đã che)',
        headers: ['Tên file', 'Đường dẫn', 'Dung lượng (byte)', 'Ngày sửa',
          'Mật khẩu', 'Email', 'SĐT', 'API key/token', 'Private key',
          'Kết nối DB', 'JWT', 'Tên file nhạy cảm', 'Git'],
        rows: findings.map(function (f) {
          var c = f.counts || {};
          return [f.name, displayPath(f.path), f.size, fmtDate(f.modified_ms),
            c.password || 0, c.email || 0, c.phone || 0, c.api_key || 0,
            c.private_key || 0, c.db_connection || 0, c.jwt || 0,
            f.filename_flag ? 'Có' : '', Tools.gitStatusLabel(f.git_status)];
        })
      };
    }
    if (view === 'library') {
      return {
        title: 'Báo cáo thư viện ngốn đĩa',
        headers: ['Thư mục', 'Đường dẫn', 'Project', 'Dung lượng (byte)',
          'Dung lượng', 'Số file', 'Ngày sửa'],
        rows: libraryEntries.map(function (e) {
          return [e.name, displayPath(e.path), displayPath(e.parent_dir),
            e.size, fmtBytes(e.size), e.file_count, fmtDate(e.modified_ms)];
        })
      };
    }
    if (view === 'similar') {
      var similarRows = [];
      similarGroups.forEach(function (g, gi) {
        g.files.forEach(function (f) {
          similarRows.push([gi + 1, f.name, displayPath(f.path), f.size,
            fmtBytes(f.size), fmtDate(f.modified_ms),
            f.width && f.height ? f.width + 'x' + f.height : '',
            f.similarity != null ? f.similarity + '%' : '', f.dhash || '',
            findingsByPath.has(f.path) ? 'Nhạy cảm' : '']);
        });
      });
      return {
        title: 'Báo cáo ảnh gần giống (dHash)',
        headers: ['Nhóm', 'Tên file', 'Đường dẫn', 'Dung lượng (byte)',
          'Dung lượng', 'Ngày sửa', 'Kích thước ảnh', 'Độ giống', 'dHash',
          'Cảnh báo'],
        rows: similarRows
      };
    }
    if (view === 'compare') {
      return {
        title: 'Báo cáo so sánh A/B',
        headers: ['Kết quả', 'Bên', 'Tên file', 'Đường dẫn',
          'Dung lượng (byte)', 'Dung lượng', 'Ngày sửa', 'Bản trùng ở B'],
        rows: displayedCompareEntries().map(function (e) {
          return [COMPARE_LABELS[e.status] || e.status,
            (e.side || '').toUpperCase(), e.name, displayPath(e.path),
            e.size, fmtBytes(e.size), fmtDate(e.modified_ms),
            displayPath(e.counterpart || '')];
        })
      };
    }
    return {
      title: 'Báo cáo dọn đĩa',
      headers: ['Loại', 'Tên', 'Đường dẫn', 'Dung lượng (byte)', 'Dung lượng',
        'Ngày sửa', 'Chi tiết'],
      rows: displayedDiskEntries().map(function (e) {
        return [(e.kinds || [e.kind]).map(function (kind) {
          return DISK_KIND_LABELS[kind] || kind;
        }).join(' + '), e.name, displayPath(e.path), e.size,
          fmtBytes(e.size), fmtDate(e.modified_ms), displayPath(e.detail || '')];
      })
    };
  }
  function downloadInBrowser(name, content, mime) {
    var blob = new Blob([content], { type: mime });
    var url = URL.createObjectURL(blob);
    var a = document.createElement('a');
    a.href = url;
    a.download = name;
    a.click();
    setTimeout(function () { URL.revokeObjectURL(url); }, 2000);
  }
  function saveTextViaDialog(defaultName, extensions, content, doneMessage) {
    if (!isTauri) {
      downloadInBrowser(defaultName, content, 'text/plain;charset=utf-8');
      demoToast(doneMessage + ' (demo tải xuống trình duyệt).');
      return;
    }
    invoke('pick_save_path', { defaultName: defaultName, extensions: extensions })
      .then(function (path) {
        if (!path) return;
        return invoke('write_text_file', { path: path, content: content })
          .then(function () { toast(doneMessage + ': ' + displayPath(path)); });
      })
      .catch(function (err) { toast('Không lưu được file: ' + err, true); });
  }
  function exportReport(kind) {
    var report = reportRowsForView();
    if (!report.rows.length) {
      toast('Tab hiện tại chưa có kết quả để xuất.', true);
      return;
    }
    var stamp = new Date().toISOString().slice(0, 10);
    if (kind === 'csv') {
      saveTextViaDialog('duplicate-file-cleaner-' + stamp + '.csv', ['csv'],
        Tools.buildCsv([report.headers].concat(report.rows)),
        'Đã xuất CSV ' + report.rows.length + ' dòng');
    } else {
      saveTextViaDialog('duplicate-file-cleaner-' + stamp + '.html', ['html'],
        Tools.buildHtmlReport(report.title, report.headers, report.rows,
          new Date().toLocaleString('vi-VN')),
        'Đã xuất HTML ' + report.rows.length + ' dòng');
    }
  }
  /* Xuất danh sách file đã chọn: tick ô xóa trước, chưa tick thì bôi đen. */
  function selectedExportItems() {
    var ids = effectiveDeleteIds();
    var groupLabel = {};
    var sourceGroups = view === 'similar' ? similarGroups
      : view === 'dup' ? groups : [];
    sourceGroups.forEach(function (g, gi) {
      g.files.forEach(function (f) {
        groupLabel[f.id] = (view === 'similar' ? 'Nhóm ảnh giống ' : 'Nhóm trùng ') +
          (gi + 1);
      });
    });
    var items = [];
    ids.forEach(function (id) {
      var f = allFilesById.get(id);
      if (!f) return;
      var status = groupLabel[f.id] || '';
      if (view === 'sensitive') {
        var c = f.counts || {};
        var kinds = [];
        if (c.password) kinds.push('Mật khẩu×' + c.password);
        if (c.email) kinds.push('Email×' + c.email);
        if (c.phone) kinds.push('SĐT×' + c.phone);
        if (c.api_key) kinds.push('API key/token×' + c.api_key);
        if (c.private_key) kinds.push('Private key×' + c.private_key);
        if (c.db_connection) kinds.push('Kết nối DB×' + c.db_connection);
        if (c.jwt) kinds.push('JWT×' + c.jwt);
        if (f.filename_flag) kinds.push('Tên file nhạy cảm');
        status = (kinds.join(' · ') || 'Nhạy cảm') +
          (f.git_status ? ' · Git: ' + Tools.gitStatusLabel(f.git_status) : '');
      } else if (view === 'library') {
        status = (f.kind || f.name || '') + ' · ' +
          fmtNum(f.file_count || 0) + ' file · project ' +
          displayPath(f.parent_dir || '');
      } else if (view === 'disk') {
        status = (f.kinds || [f.kind]).map(function (kind) {
          return DISK_KIND_LABELS[kind] || kind;
        }).join(' + ') + (f.detail ? ' · đích: ' + displayPath(f.detail) : '');
      } else if (view === 'compare') {
        status = (COMPARE_LABELS[f.status] || f.status || '') +
          (f.counterpart ? ' · bản trùng ở B: ' + displayPath(f.counterpart) : '');
      } else if (findingsByPath.has(f.path)) {
        status += (status ? ' · ' : '') + 'Nhạy cảm';
      }
      items.push({
        path: displayPath(f.path), name: f.name || nameOf(f.path),
        size: f.size, sizeText: fmtBytes(f.size),
        modifiedText: fmtDate(f.modified_ms), status: status
      });
    });
    return items;
  }
  function exportSelected(kind) {
    var items = selectedExportItems();
    if (!items.length) {
      toast('Chưa chọn file nào. Tick ô xóa hoặc bôi đen file trước rồi xuất.', true);
      return;
    }
    var name = Tools.selectedExportFilename(new Date(), kind);
    if (kind === 'csv') {
      saveTextViaDialog(name, ['csv'], Tools.buildSelectedCsv(items),
        'Đã xuất danh sách ' + items.length + ' file đã chọn ra CSV');
    } else {
      saveTextViaDialog(name, ['txt'], Tools.buildSelectedTxt(items),
        'Đã xuất danh sách ' + items.length + ' file đã chọn ra TXT');
    }
  }
  function saveSession() {
    var data = currentSessionData();
    if (!data.groups.length && !data.findings.length &&
        !data.library.length && !data.disk.length &&
        !data.similar.length && !data.compare.length) {
      toast('Chưa có kết quả quét nào để lưu phiên.', true);
      return;
    }
    var stamp = new Date().toISOString().slice(0, 10);
    saveTextViaDialog('phien-quet-' + stamp + '.json', ['json'],
      JSON.stringify(data, null, 2), 'Đã lưu phiên quét');
  }
  function applySessionData(data) {
    if (!data || data.app !== 'duplicate-file-cleaner') {
      toast('File không phải phiên quét của Duplicate File Cleaner.', true);
      return;
    }
    includeDirs = (data.includeDirs || []).slice();
    excludeDirs = (data.excludeDirs || []).slice();
    groups = (data.groups || []).map(normalizeGroup);
    findings = (data.findings || []).map(normalizeFinding);
    libraryEntries = (data.library || []).map(function (e) {
      var entry = normalizeFile(e);
      entry._isDir = true;
      return entry;
    });
    diskEntries = (data.disk || []).map(function (e) {
      var entry = normalizeFile(e);
      entry._isDir = (entry.kinds || []).indexOf('empty_dir') >= 0;
      return entry;
    });
    similarGroups = (data.similar || []).map(normalizeSimilarGroup);
    compareEntries = (data.compare || []).map(normalizeFile);
    if (data.compareDirA) els.compareDirA.value = data.compareDirA;
    if (data.compareDirB) els.compareDirB.value = data.compareDirB;
    rebuildFindingsIndex();
    dupState = Sel.createState();
    sensState = Sel.createState();
    libState = Sel.createState();
    diskState = Sel.createState();
    similarState = Sel.createState();
    compareState = Sel.createState();
    renderChips();
    view = groups.length ? 'dup'
      : findings.length ? 'sensitive'
      : libraryEntries.length ? 'library'
      : diskEntries.length ? 'disk'
      : similarGroups.length ? 'similar' : 'compare';
    refresh(false);
    updatePreview();
    var summary = Tools.sessionSummary(data);
    setProgress(100,
      'Đã mở phiên quét lưu lúc ' + (data.saved_at || '?') + ': ' +
      fmtNum(summary.groups) + ' nhóm trùng, ' + fmtNum(summary.findings) +
      ' file nhạy cảm, ' + fmtNum(summary.libraryDirs) + ' thư mục thư viện, ' +
      fmtNum(summary.diskItems) + ' mục dọn đĩa, ' +
      fmtNum(summary.similarGroups || 0) + ' nhóm ảnh giống, ' +
      fmtNum(summary.compareItems || 0) + ' mục A/B.', null, true);
    toast('Đã mở phiên quét. Kết quả là dữ liệu đã lưu, file trên đĩa có thể đã thay đổi.');
  }
  function openSession() {
    if (!isTauri) {
      toast('Mở phiên cần bản ứng dụng Windows; demo chỉ xuất/lưu mẫu.', true);
      return;
    }
    invoke('pick_open_path', { extensions: ['json'] }).then(function (path) {
      if (!path) return;
      return invoke('read_text_file', { path: path }).then(function (text) {
        applySessionData(JSON.parse(text));
      });
    }).catch(function (err) {
      toast('Không mở được phiên: ' + err, true);
    });
  }
  /* So sánh tổng với phiên quét trước (lưu tóm tắt trong localStorage). */
  function noteSessionComparison() {
    try {
      var current = Tools.sessionSummary(currentSessionData());
      var previous = JSON.parse(
        localStorage.getItem('dup-cleaner-last-summary') || 'null');
      localStorage.setItem('dup-cleaner-last-summary', JSON.stringify(current));
      if (!previous) return '';
      var diff = {};
      Object.keys(current).forEach(function (key) {
        diff[key] = current[key] - (previous[key] || 0);
      });
      function signed(n) { return (n > 0 ? '+' : '') + fmtNum(n); }
      var parts = [];
      if (diff.groups) parts.push('nhóm trùng ' + signed(diff.groups));
      if (diff.findings) parts.push('file nhạy cảm ' + signed(diff.findings));
      if (diff.libraryBytes) {
        parts.push('thư viện ' + (diff.libraryBytes > 0 ? '+' : '-') +
          fmtBytes(Math.abs(diff.libraryBytes)));
      }
      if (diff.diskItems) parts.push('mục dọn đĩa ' + signed(diff.diskItems));
      if (diff.similarGroups) parts.push('nhóm ảnh giống ' + signed(diff.similarGroups));
      if (diff.compareDuplicates) {
        parts.push('A đã có ở B ' + signed(diff.compareDuplicates));
      }
      return parts.length ? ' So với phiên trước: ' + parts.join(' · ') + '.' : '';
    } catch (e) {
      return '';
    }
  }

  /* ================= Hồ sơ quét + thư mục gần đây ================= */
  var userProfiles = [];
  var recentDirs = [];
  function captureProfileConfig() {
    return {
      fileType: els.fileType.value,
      minSize: els.minSize.value, minUnit: els.minUnit.value,
      maxSize: els.maxSize.value, maxUnit: els.maxUnit.value,
      excludeExt: els.excludeExt.value,
      skipHidden: els.skipHidden.checked, skipSystem: els.skipSystem.checked,
      useCache: els.useCache.checked, threadCount: els.threadCount.value,
      skipLibraryDirs: els.skipLibraryDirs.checked,
      excludeDirNames: els.excludeDirNames.value,
      sensEnabled: els.sensEnabled.checked,
      sensPassword: els.sensPassword.checked, sensEmail: els.sensEmail.checked,
      sensPhone: els.sensPhone.checked, sensApiKey: els.sensApiKey.checked,
      sensPrivateKey: els.sensPrivateKey.checked, sensDb: els.sensDb.checked,
      sensJwt: els.sensJwt.checked, sensMaxMb: els.sensMaxMb.value,
      similarThreshold: els.similarThreshold.value,
      compareDirA: els.compareDirA.value, compareDirB: els.compareDirB.value
    };
  }
  function applyProfile(profile) {
    if (!profile) return;
    var c = profile.config || {};
    function setValue(el, value) { if (value != null) el.value = value; }
    function setChecked(el, value) { if (value != null) el.checked = !!value; }
    setValue(els.fileType, c.fileType);
    setValue(els.minSize, c.minSize); setValue(els.minUnit, c.minUnit);
    setValue(els.maxSize, c.maxSize); setValue(els.maxUnit, c.maxUnit);
    setValue(els.excludeExt, c.excludeExt);
    setChecked(els.skipHidden, c.skipHidden);
    setChecked(els.skipSystem, c.skipSystem);
    setChecked(els.useCache, c.useCache);
    setValue(els.threadCount, c.threadCount);
    setChecked(els.skipLibraryDirs, c.skipLibraryDirs);
    if (c.excludeDirNames != null) els.excludeDirNames.value = c.excludeDirNames;
    setChecked(els.sensEnabled, c.sensEnabled);
    setChecked(els.sensPassword, c.sensPassword);
    setChecked(els.sensEmail, c.sensEmail);
    setChecked(els.sensPhone, c.sensPhone);
    setChecked(els.sensApiKey, c.sensApiKey);
    setChecked(els.sensPrivateKey, c.sensPrivateKey);
    setChecked(els.sensDb, c.sensDb);
    setChecked(els.sensJwt, c.sensJwt);
    setValue(els.sensMaxMb, c.sensMaxMb);
    setValue(els.similarThreshold, c.similarThreshold);
    setValue(els.compareDirA, c.compareDirA);
    setValue(els.compareDirB, c.compareDirB);
    if (!profile.preset) {
      includeDirs = (profile.includeDirs || []).slice();
      excludeDirs = (profile.excludeDirs || []).slice();
      renderChips();
    }
    updateLibraryConfigUI();
    updateSensitiveConfigUI();
    persistExcludeSettings();
    toast('Đã áp dụng hồ sơ "' + profile.name + '"' +
      (profile.preset ? ' (giữ nguyên thư mục đã chọn).' : '.'));
  }
  function persistExcludeSettings() {
    try {
      localStorage.setItem('dup-cleaner-exclude-extensions', els.excludeExt.value);
      localStorage.setItem('dup-cleaner-exclude-dir-names', els.excludeDirNames.value);
      localStorage.setItem('dup-cleaner-skip-library-dirs',
        els.skipLibraryDirs.checked ? '1' : '0');
    } catch (e) { /* bỏ qua */ }
  }
  function allProfiles() {
    return Tools.PRESET_PROFILES.concat(userProfiles);
  }
  function renderProfileOptions(selectedId) {
    els.profileSelect.innerHTML = allProfiles().map(function (p) {
      return '<option value="' + esc(p.id) + '">' +
        esc(p.name) + (p.preset ? ' (mẫu)' : '') + '</option>';
    }).join('');
    if (selectedId) els.profileSelect.value = selectedId;
    var current = allProfiles().find(function (p) {
      return p.id === els.profileSelect.value;
    });
    els.btnProfileDelete.disabled = !current || current.preset;
  }
  function saveUserProfiles() {
    try {
      localStorage.setItem('dup-cleaner-profiles', JSON.stringify(userProfiles));
    } catch (e) { /* bỏ qua */ }
  }
  function initProfiles() {
    try {
      userProfiles = Tools.parseProfiles(localStorage.getItem('dup-cleaner-profiles'));
    } catch (e) { userProfiles = []; }
    renderProfileOptions();
  }
  function renderRecentDirs() {
    els.recentDirs.innerHTML = '<option value="">— chọn để thêm —</option>' +
      recentDirs.map(function (dir) {
        return '<option value="' + esc(dir) + '">' + esc(displayPath(dir)) + '</option>';
      }).join('');
    els.recentDirs.value = '';
  }
  function rememberRecentDirs(dirs) {
    if (!dirs || !dirs.length) return;
    recentDirs = Tools.mergeRecentDirs(recentDirs, dirs, 10);
    try {
      localStorage.setItem('dup-cleaner-recent-dirs', JSON.stringify(recentDirs));
    } catch (e) { /* bỏ qua */ }
    renderRecentDirs();
  }
  function initRecentDirs() {
    try {
      var saved = JSON.parse(localStorage.getItem('dup-cleaner-recent-dirs') || '[]');
      recentDirs = Tools.mergeRecentDirs([], Array.isArray(saved) ? saved : [], 10);
    } catch (e) { recentDirs = []; }
    renderRecentDirs();
  }

  /* ================= Theme ================= */
  function applyTheme(theme) {
    document.documentElement.setAttribute('data-theme', theme);
    els.btnTheme.textContent = theme === 'dark' ? '☀ Sáng' : '🌙 Tối';
    try { localStorage.setItem('dup-cleaner-theme', theme); } catch (e) { /* bỏ qua */ }
  }
  function initTheme() {
    var saved = null;
    try { saved = localStorage.getItem('dup-cleaner-theme'); } catch (e) { /* bỏ qua */ }
    if (saved === 'dark' || saved === 'light') { applyTheme(saved); return; }
    var prefersDark = window.matchMedia &&
      window.matchMedia('(prefers-color-scheme: dark)').matches;
    applyTheme(prefersDark ? 'dark' : 'light');
  }

  /* ================= Gắn sự kiện UI ================= */
  function setCommonConfigOpen(open) {
    els.commonConfig.hidden = !open;
    els.btnToggleConfig.setAttribute('aria-expanded', String(open));
    els.btnToggleConfig.textContent = open
      ? '⚙ Cấu hình chung ▴' : '⚙ Cấu hình chung ▾';
    try {
      localStorage.setItem('dup-cleaner-common-config-open', open ? '1' : '0');
    } catch (e) { /* bỏ qua */ }
  }
  function setAdvancedOpen(open) {
    els.advancedPanel.hidden = !open;
    els.btnAdvanced.setAttribute('aria-expanded', String(open));
    els.btnAdvanced.textContent = open ? 'Nâng cao ▴' : 'Nâng cao ▾';
    try {
      localStorage.setItem('dup-cleaner-advanced-open', open ? '1' : '0');
    } catch (e) { /* bỏ qua */ }
  }
  function bindUi() {
    els.btnAddFolder.addEventListener('click', function () { pickFolders('include'); });
    els.btnExclude.addEventListener('click', function () { pickFolders('exclude'); });
    document.addEventListener('click', function (e) {
      var chipBtn = e.target.closest ? e.target.closest('[data-chip-kind]') : null;
      if (chipBtn) {
        var idx = parseInt(chipBtn.getAttribute('data-chip-index'), 10);
        if (chipBtn.getAttribute('data-chip-kind') === 'include') includeDirs.splice(idx, 1);
        else excludeDirs.splice(idx, 1);
        renderChips();
      }
      if (!els.contextMenu.contains(e.target)) hideContextMenu();
      var btn = e.target.closest ? e.target.closest('button') : null;
      if (btn && !els.modalOverlay.contains(btn)) btn.blur();
    });

    els.sensEnabled.addEventListener('change', updateSensitiveConfigUI);
    els.btnScan.addEventListener('click', function () { startScan('dup'); });
    els.btnScanSensitive.addEventListener('click', function () { startScan('sensitive'); });
    els.btnScanLibrary.addEventListener('click', function () { startScan('library'); });
    els.recentDirs.addEventListener('change', function () {
      if (els.recentDirs.value) addIncludeDir(els.recentDirs.value);
      els.recentDirs.value = '';
    });
    els.profileSelect.addEventListener('change', function () {
      renderProfileOptions(els.profileSelect.value);
    });
    els.btnProfileApply.addEventListener('click', function () {
      var profile = allProfiles().find(function (p) {
        return p.id === els.profileSelect.value;
      });
      applyProfile(profile);
    });
    els.btnProfileSave.addEventListener('click', function () {
      var name = els.profileName.value.trim();
      if (!name) {
        toast('Nhập tên hồ sơ trước khi lưu.', true);
        els.profileName.focus();
        return;
      }
      var existing = userProfiles.find(function (p) {
        return p.name.toLowerCase() === name.toLowerCase();
      });
      var profile = Tools.normalizeProfile({
        id: existing ? existing.id : 'profile-' + Date.now(),
        name: name,
        includeDirs: includeDirs.slice(),
        excludeDirs: excludeDirs.slice(),
        config: captureProfileConfig()
      });
      if (existing) {
        userProfiles[userProfiles.indexOf(existing)] = profile;
      } else {
        userProfiles.push(profile);
      }
      saveUserProfiles();
      renderProfileOptions(profile.id);
      els.profileName.value = '';
      toast('Đã lưu hồ sơ "' + name + '".');
    });
    els.btnProfileDelete.addEventListener('click', function () {
      var profile = userProfiles.find(function (p) {
        return p.id === els.profileSelect.value;
      });
      if (!profile) return;
      askConfirm('Xóa hồ sơ?',
        '<p>Xóa hồ sơ <b>' + esc(profile.name) + '</b>? Cấu hình hiện tại trên ' +
        'giao diện không bị ảnh hưởng.</p>',
        'Xóa hồ sơ',
        function () {
          userProfiles = userProfiles.filter(function (p) { return p.id !== profile.id; });
          saveUserProfiles();
          renderProfileOptions();
          toast('Đã xóa hồ sơ "' + profile.name + '".');
        });
    });
    els.previewBody.addEventListener('click', function (e) {
      var btn = e.target.closest ? e.target.closest('[data-add-gitignore]') : null;
      if (!btn) return;
      var finding = findings.find(function (f) {
        return f.id === btn.getAttribute('data-add-gitignore');
      });
      requestAddGitignore(finding);
    });
    els.btnConfirmCancel.addEventListener('click', closeConfirm);
    els.btnConfirmOk.addEventListener('click', function () {
      var action = pendingConfirm;
      closeConfirm();
      if (action) action();
    });
    els.confirmOverlay.addEventListener('click', function (e) {
      if (e.target === els.confirmOverlay) closeConfirm();
    });
    els.btnPause.addEventListener('click', pauseResume);
    els.btnCancel.addEventListener('click', cancelScan);
    els.btnDemo50k.addEventListener('click', function () {
      var t0 = performance.now();
      groups = demo50k();
      dupState = Sel.createState();
      view = 'dup';
      refresh(false);
      updatePreview();
      demoToast('Đã tạo 10.000 nhóm × 5 file = 50.000 dòng mẫu trong ' +
        Math.round(performance.now() - t0) + ' ms. Cuộn thử — chỉ render vùng nhìn thấy.');
    });

    els.tabDup.addEventListener('click', function () { switchView('dup'); });
    els.tabSensitive.addEventListener('click', function () { switchView('sensitive'); });
    els.tabLibrary.addEventListener('click', function () { switchView('library'); });
    els.tabDisk.addEventListener('click', function () { switchView('disk'); });
    els.tabSimilar.addEventListener('click', function () { switchView('similar'); });
    els.tabCompare.addEventListener('click', function () { switchView('compare'); });
    els.btnScanDisk.addEventListener('click', function () { startScan('disk'); });
    els.btnScanSimilar.addEventListener('click', function () { startScan('similar'); });
    els.btnCompare.addEventListener('click', function () { startScan('compare'); });
    els.btnHardlink.addEventListener('click', requestHardlink);
    els.compareFilter.addEventListener('change', function () {
      if (view !== 'compare') switchView('compare');
      else refresh(false);
    });
    function pickCompareDir(input, demoDir) {
      if (!isTauri) {
        input.value = demoDir;
        demoToast('Đã chọn thư mục mẫu ' + demoDir + '.');
        return;
      }
      invoke('pick_folders').then(function (dirs) {
        if (dirs && dirs.length) input.value = dirs[0];
      }).catch(function (err) {
        toast('Không mở được hộp chọn thư mục: ' + err, true);
      });
    }
    els.btnPickCompareA.addEventListener('click', function () {
      pickCompareDir(els.compareDirA, 'D:\\Tài liệu mẫu');
    });
    els.btnPickCompareB.addEventListener('click', function () {
      pickCompareDir(els.compareDirB, 'E:\\Sao lưu mẫu');
    });
    els.diskFilter.addEventListener('change', function () {
      if (view !== 'disk') switchView('disk');
      else refresh(false);
    });
    els.btnToggleConfig.addEventListener('click', function () {
      setCommonConfigOpen(els.commonConfig.hidden);
      renderRows();
    });
    els.btnAdvanced.addEventListener('click', function () {
      setAdvancedOpen(els.advancedPanel.hidden);
      renderRows();
    });
    els.btnExportSelectedCsv.addEventListener('click', function () { exportSelected('csv'); });
    els.btnExportSelectedTxt.addEventListener('click', function () { exportSelected('txt'); });
    els.btnExportCsv.addEventListener('click', function () { exportReport('csv'); });
    els.btnExportHtml.addEventListener('click', function () { exportReport('html'); });
    els.btnSaveSession.addEventListener('click', saveSession);
    els.btnOpenSession.addEventListener('click', openSession);
    els.onlySensitive.addEventListener('change', function () { refresh(true); });

    els.btnAuto.addEventListener('click', function () {
      var mode = els.autoMode.value;
      var targetState = view === 'similar' ? similarState : dupState;
      var targetGroups = view === 'similar' ? similarGroups : groups;
      if (mode === 'none') {
        targetState.checkedIds.clear();
        refresh(true);
        toast('Đã bỏ tick xóa tất cả.');
        return;
      }
      var sensitive = sensitiveIdPathSet();
      var withGuard = Sel.autoSelect(targetGroups, mode, sensitive);
      var withoutGuard = Sel.autoSelect(targetGroups, mode, null);
      targetState.checkedIds = withGuard;
      refresh(true);
      var skippedSensitive = withoutGuard.size - withGuard.size;
      toast('Đã tự tick xóa ' + withGuard.size + ' file' +
        (view === 'similar'
          ? ' (ảnh gần giống không phải trùng hệt — kiểm tra preview trước khi xóa)'
          : '') +
        (skippedSensitive > 0
          ? ' (giữ lại ' + skippedSensitive + ' file nhạy cảm cho bạn tự quyết định).'
          : '.'));
    });
    els.btnDelete.addEventListener('click', function () {
      requestDelete(effectiveDeleteIds(), false);
    });
    els.btnPreviewToggle.addEventListener('click', function () {
      previewVisible = !previewVisible;
      els.preview.hidden = !previewVisible;
      els.btnPreviewToggle.textContent = previewVisible ? 'Ẩn preview' : 'Hiện preview';
      els.btnPreviewToggle.setAttribute('aria-pressed', previewVisible);
      renderRows();
      updatePreview();
    });
    els.btnTheme.addEventListener('click', function () {
      var current = document.documentElement.getAttribute('data-theme');
      applyTheme(current === 'dark' ? 'light' : 'dark');
    });

    els.btnOpen.addEventListener('click', function () { openFocused('open'); });
    els.btnReveal.addEventListener('click', function () { openFocused('reveal'); });
    els.btnPreviewDelete.addEventListener('click', function () {
      var f = focusedFile();
      if (f) requestDelete(new Set([f.id]), false);
      else toast('Chưa chọn file nào.', true);
    });

    /* Bảng: click / dblclick / chuột phải / checkbox / rename */
    els.rows.addEventListener('click', function (e) {
      if (e.target.closest('.row-check') || e.target.closest('.rename-input')) return;
      var rowEl = e.target.closest('.row-file');
      if (!rowEl) return;
      if (renamingId) renamingId = null;
      var index = parseInt(rowEl.getAttribute('data-file-index'), 10);
      Sel.click(state(), fileIds, index, {
        ctrl: e.ctrlKey || e.metaKey, shift: e.shiftKey
      });
      renderRows();
      updateStatus();
      updatePreview();
      els.viewport.focus();
    });
    els.rows.addEventListener('change', function (e) {
      var cb = e.target.closest('.row-check');
      if (!cb) return;
      Sel.setChecked(state(), [cb.getAttribute('data-id')], cb.checked);
      renderRows();
      updateStatus();
      cb.blur();
    });
    els.rows.addEventListener('dblclick', function (e) {
      if (e.target.closest('.row-check') || e.target.closest('.rename-input')) return;
      if (e.target.closest('.row-file')) openFocused('open');
    });
    els.rows.addEventListener('contextmenu', function (e) {
      var rowEl = e.target.closest('.row-file');
      if (!rowEl) return;
      e.preventDefault();
      var id = rowEl.getAttribute('data-id');
      var index = parseInt(rowEl.getAttribute('data-file-index'), 10);
      if (!state().selectedIds.has(id)) {
        Sel.click(state(), fileIds, index, {});
        renderRows();
        updateStatus();
        updatePreview();
      }
      showContextMenu(e.clientX, e.clientY);
    });
    els.rows.addEventListener('keydown', function (e) {
      if (!e.target.closest('.rename-input')) return;
      e.stopPropagation();
      if (e.key === 'Enter') {
        e.preventDefault();
        saveRename(e.target.value);
      } else if (e.key === 'Escape') {
        e.preventDefault();
        cancelRename();
      }
    });
    var scrollRaf = false;
    els.viewport.addEventListener('scroll', function () {
      hideContextMenu();
      if (scrollRaf) return;
      scrollRaf = true;
      requestAnimationFrame(function () {
        scrollRaf = false;
        renderRows();
      });
    });
    window.addEventListener('resize', function () {
      hideContextMenu();
      renderRows();
    });

    els.contextMenu.addEventListener('click', function (e) {
      var btn = e.target.closest('[data-act]');
      if (!btn) return;
      hideContextMenu();
      handleAction(btn.getAttribute('data-act'), e);
    });

    els.modalConfirmCheck.addEventListener('change', function () {
      els.btnModalDelete.disabled = !els.modalConfirmCheck.checked;
    });
    els.btnModalCancel.addEventListener('click', closeModal);
    els.btnModalDelete.addEventListener('click', performDelete);
    els.modalOverlay.addEventListener('click', function (e) {
      if (e.target === els.modalOverlay) closeModal();
    });

    /* Kéo-thả HTML5 (fallback demo; Tauri dùng onDragDropEvent) */
    window.addEventListener('dragover', function (e) {
      e.preventDefault();
      document.body.classList.add('drag-over');
    });
    window.addEventListener('dragleave', function (e) {
      if (!e.relatedTarget) document.body.classList.remove('drag-over');
    });
    window.addEventListener('drop', function (e) {
      e.preventDefault();
      document.body.classList.remove('drag-over');
      if (isTauri) return; /* Tauri tự xử lý qua onDragDropEvent */
      var files = (e.dataTransfer && e.dataTransfer.files) || [];
      var added = 0;
      for (var i = 0; i < files.length; i++) {
        addIncludeDir(files[i].path || ('D:\\Kéo thả demo\\' + files[i].name));
        added++;
      }
      if (added) demoToast('Đã thêm ' + added + ' mục kéo-thả (demo).');
    });

    window.DupShortcuts.attach({
      onAction: function (action, event) { handleAction(action, event); }
    });
  }

  /* ================= Khởi tạo ================= */
  try {
    var savedExcludeExt = localStorage.getItem('dup-cleaner-exclude-extensions');
    if (savedExcludeExt) els.excludeExt.value = savedExcludeExt;
  } catch (e) { /* bỏ qua */ }
  els.excludeExt.addEventListener('input', function () {
    try {
      localStorage.setItem('dup-cleaner-exclude-extensions', els.excludeExt.value);
    } catch (e) { /* bỏ qua */ }
  });
  /* Loại trừ thư mục thư viện/build: mặc định BẬT với danh sách sẵn;
     nhớ cả công tắc lẫn danh sách đã sửa cho lần mở sau. */
  els.excludeDirNames.value = Fmt.defaultExcludeDirNamesText();
  try {
    var savedDirNames = localStorage.getItem('dup-cleaner-exclude-dir-names');
    if (savedDirNames !== null) els.excludeDirNames.value = savedDirNames;
    if (localStorage.getItem('dup-cleaner-skip-library-dirs') === '0') {
      els.skipLibraryDirs.checked = false;
    }
  } catch (e) { /* bỏ qua */ }
  els.excludeDirNames.addEventListener('input', function () {
    try {
      localStorage.setItem('dup-cleaner-exclude-dir-names', els.excludeDirNames.value);
    } catch (e) { /* bỏ qua */ }
  });
  els.skipLibraryDirs.addEventListener('change', function () {
    try {
      localStorage.setItem('dup-cleaner-skip-library-dirs',
        els.skipLibraryDirs.checked ? '1' : '0');
    } catch (e) { /* bỏ qua */ }
    updateLibraryConfigUI();
  });
  els.btnResetExcludeDirs.addEventListener('click', function () {
    els.excludeDirNames.value = Fmt.defaultExcludeDirNamesText();
    try {
      localStorage.setItem('dup-cleaner-exclude-dir-names', els.excludeDirNames.value);
    } catch (e) { /* bỏ qua */ }
  });
  updateLibraryConfigUI();
  initTheme();
  /* Cấu hình riêng của tab Nhạy cảm nằm trong panel của tab đó. */
  var sensPanel = document.querySelector('[data-tab-panel="sensitive"]');
  var sensHome = document.getElementById('sensitiveConfigHome');
  if (sensPanel && sensHome && sensHome.firstElementChild) {
    sensPanel.appendChild(sensHome.firstElementChild);
  }
  try {
    setCommonConfigOpen(
      localStorage.getItem('dup-cleaner-common-config-open') === '1');
    setAdvancedOpen(localStorage.getItem('dup-cleaner-advanced-open') === '1');
    var savedView = localStorage.getItem('dup-cleaner-view');
    if (['dup', 'sensitive', 'library', 'disk', 'similar', 'compare']
        .indexOf(savedView) >= 0) {
      view = savedView;
    }
  } catch (e) { /* bỏ qua */ }
  initProfiles();
  initRecentDirs();
  bindUi();
  renderChips();
  updateSensitiveConfigUI();
  updateScanUI();
  if (!isTauri) {
    els.demoBanner.hidden = false;
    els.btnDemo50k.hidden = false;
    setProgress(0, 'Chế độ demo — bấm “Quét file trùng” hoặc “Quét nhạy cảm” để nạp dữ liệu mẫu.');
  } else {
    registerTauriEvents();
    setProgress(0, 'Sẵn sàng. Thêm thư mục rồi bấm “Quét file trùng” hoặc “Quét nhạy cảm”.');
  }
  refresh(false);
})();
