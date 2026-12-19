'use strict';
/* Pure helpers for the IT / disk-cleanup / advanced-duplicate packages:
   scan profiles, recent folders, library totals, Git labels, report
   export (CSV/HTML), scan sessions and image similarity grouping.
   Works in browser (window.DupTools) and Node (module.exports). */
(function (root, factory) {
  var api = factory();
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  if (root) root.DupTools = api;
})(typeof window !== 'undefined' ? window : null, function () {

  /* ---------- Hồ sơ quét ---------- */
  var PRESET_PROFILES = [
    {
      id: 'preset-code-it', name: 'Code IT', preset: true,
      config: {
        fileType: 'all', minSize: '1', minUnit: 'KB', maxSize: '', maxUnit: 'MB',
        excludeExt: 'd.ts, map, log, tmp', skipHidden: true, skipSystem: true,
        useCache: true, threadCount: '', skipLibraryDirs: true,
        excludeDirNames: null, sensEnabled: true, sensPassword: true,
        sensEmail: true, sensPhone: true, sensApiKey: true,
        sensPrivateKey: true, sensDb: true, sensJwt: true, sensMaxMb: '10'
      }
    },
    {
      id: 'preset-docs', name: 'Tài liệu', preset: true,
      config: {
        fileType: 'doc', minSize: '1', minUnit: 'KB', maxSize: '', maxUnit: 'MB',
        excludeExt: 'tmp, bak', skipHidden: true, skipSystem: true,
        useCache: true, threadCount: '', skipLibraryDirs: true,
        excludeDirNames: null, sensEnabled: true, sensPassword: true,
        sensEmail: true, sensPhone: true, sensApiKey: false,
        sensPrivateKey: false, sensDb: false, sensJwt: false, sensMaxMb: '10'
      }
    },
    {
      id: 'preset-media', name: 'Ảnh + Video', preset: true,
      config: {
        fileType: 'media', minSize: '10', minUnit: 'KB', maxSize: '', maxUnit: 'MB',
        excludeExt: '', skipHidden: true, skipSystem: true,
        useCache: true, threadCount: '', skipLibraryDirs: true,
        excludeDirNames: null, sensEnabled: false, sensPassword: true,
        sensEmail: true, sensPhone: true, sensApiKey: true,
        sensPrivateKey: true, sensDb: true, sensJwt: true, sensMaxMb: '10'
      }
    },
    {
      id: 'preset-whole-drive', name: 'Toàn bộ ổ', preset: true,
      config: {
        fileType: 'all', minSize: '0', minUnit: 'KB', maxSize: '', maxUnit: 'MB',
        excludeExt: '', skipHidden: false, skipSystem: true,
        useCache: true, threadCount: '', skipLibraryDirs: false,
        excludeDirNames: null, sensEnabled: true, sensPassword: true,
        sensEmail: true, sensPhone: true, sensApiKey: true,
        sensPrivateKey: true, sensDb: true, sensJwt: true, sensMaxMb: '10'
      }
    }
  ];

  function normalizeProfile(raw) {
    if (!raw || typeof raw !== 'object') return null;
    var name = String(raw.name || '').trim();
    if (!name) return null;
    return {
      id: String(raw.id || ('profile-' + name.toLowerCase().replace(/\s+/g, '-'))),
      name: name,
      preset: !!raw.preset,
      includeDirs: Array.isArray(raw.includeDirs) ? raw.includeDirs.slice() : [],
      excludeDirs: Array.isArray(raw.excludeDirs) ? raw.excludeDirs.slice() : [],
      config: (raw.config && typeof raw.config === 'object') ? raw.config : {}
    };
  }

  function parseProfiles(json) {
    try {
      var list = JSON.parse(json || '[]');
      if (!Array.isArray(list)) return [];
      return list.map(normalizeProfile).filter(Boolean);
    } catch (e) {
      return [];
    }
  }

  /* Thư mục gần đây: mới nhất trước, không trùng, tối đa `limit`. */
  function mergeRecentDirs(recent, added, limit) {
    var max = limit || 10;
    var out = [];
    var seen = {};
    (added || []).concat(recent || []).forEach(function (dir) {
      var key = String(dir || '').trim();
      if (!key) return;
      var folded = key.toLowerCase();
      if (seen[folded]) return;
      seen[folded] = true;
      out.push(key);
    });
    return out.slice(0, max);
  }

  /* ---------- Thư viện ngốn đĩa ---------- */
  function libraryTotals(entries) {
    var byKind = {};
    var totalBytes = 0;
    var totalFiles = 0;
    (entries || []).forEach(function (entry) {
      var kind = entry.kind || entry.name || '?';
      if (!byKind[kind]) byKind[kind] = { kind: kind, count: 0, bytes: 0, files: 0 };
      byKind[kind].count += 1;
      byKind[kind].bytes += Number(entry.size) || 0;
      byKind[kind].files += Number(entry.file_count) || 0;
      totalBytes += Number(entry.size) || 0;
      totalFiles += Number(entry.file_count) || 0;
    });
    var kinds = Object.keys(byKind).map(function (k) { return byKind[k]; });
    kinds.sort(function (a, b) { return b.bytes - a.bytes; });
    return { kinds: kinds, totalBytes: totalBytes, totalFiles: totalFiles };
  }

  /* ---------- Git ---------- */
  var GIT_LABELS = {
    tracked: 'Đang bị Git theo dõi',
    ignored: 'Đã được .gitignore che',
    untracked: 'Chưa theo dõi, chưa che',
    no_repo: 'Không thuộc repo',
    unknown: 'Không kiểm tra được Git'
  };
  function gitStatusLabel(status) {
    return GIT_LABELS[status] || GIT_LABELS.unknown;
  }
  function gitStatusClass(status) {
    return {
      tracked: 'git-tracked', ignored: 'git-ignored',
      untracked: 'git-untracked', no_repo: 'git-norepo',
      unknown: 'git-unknown'
    }[status] || 'git-unknown';
  }

  /* ---------- Xuất báo cáo CSV / HTML ---------- */
  function csvCell(value) {
    var text = String(value == null ? '' : value);
    if (/[",\r\n;]/.test(text)) return '"' + text.replace(/"/g, '""') + '"';
    return text;
  }
  /* rows: mảng mảng ô. BOM UTF-8 để Excel đọc đúng tiếng Việt. */
  function buildCsv(rows) {
    var lines = (rows || []).map(function (row) {
      return row.map(csvCell).join(',');
    });
    return '\ufeff' + lines.join('\r\n') + '\r\n';
  }
  function escapeHtml(text) {
    return String(text == null ? '' : text)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }
  function buildHtmlReport(title, headers, rows, generatedAt) {
    var head = headers.map(function (h) {
      return '<th>' + escapeHtml(h) + '</th>';
    }).join('');
    var body = (rows || []).map(function (row) {
      return '<tr>' + row.map(function (cell) {
        return '<td>' + escapeHtml(cell) + '</td>';
      }).join('') + '</tr>';
    }).join('\n');
    return '<!DOCTYPE html>\n<html lang="vi"><head><meta charset="utf-8">' +
      '<title>' + escapeHtml(title) + '</title><style>' +
      'body{font-family:"Segoe UI",Arial,sans-serif;margin:24px;color:#1c2733}' +
      'table{border-collapse:collapse;width:100%;font-size:13px}' +
      'th,td{border:1px solid #d5dde4;padding:5px 8px;text-align:left;vertical-align:top}' +
      'th{background:#eef2f5}tr:nth-child(even) td{background:#f7fafc}' +
      '.meta{color:#61707f;font-size:13px}</style></head><body>' +
      '<h1>' + escapeHtml(title) + '</h1>' +
      '<p class="meta">Duplicate File Cleaner — xuất lúc ' +
      escapeHtml(generatedAt || '') + ' · ' + (rows || []).length + ' dòng</p>' +
      '<table><thead><tr>' + head + '</tr></thead><tbody>' + body +
      '</tbody></table></body></html>\n';
  }

  /* ---------- Danh sách file trong modal + xuất file đã chọn ---------- */
  var MODAL_LIST_LIMIT = 500;
  function modalListModel(items, limit) {
    var list = items || [];
    var max = limit || MODAL_LIST_LIMIT;
    return {
      total: list.length,
      shown: Math.min(list.length, max),
      hidden: Math.max(0, list.length - max),
      items: list.slice(0, max)
    };
  }
  /* items: {path, name, size, sizeText, modifiedText, status} (path đã bỏ \\?\). */
  function buildSelectedTxt(items) {
    return (items || []).map(function (item) { return item.path || ''; })
      .join('\r\n') + ((items || []).length ? '\r\n' : '');
  }
  function buildSelectedCsv(items) {
    var rows = [['Đường dẫn', 'Tên file', 'Dung lượng (byte)', 'Dung lượng',
      'Ngày sửa', 'Nhóm / trạng thái']];
    (items || []).forEach(function (item) {
      rows.push([item.path || '', item.name || '',
        item.size == null ? '' : item.size, item.sizeText || '',
        item.modifiedText || '', item.status || '']);
    });
    return buildCsv(rows);
  }
  function selectedExportFilename(date, ext) {
    var d = date || new Date();
    function pad(n) { return (n < 10 ? '0' : '') + n; }
    return 'danh-sach-da-chon-' + d.getFullYear() + pad(d.getMonth() + 1) +
      pad(d.getDate()) + '-' + pad(d.getHours()) + pad(d.getMinutes()) +
      '.' + ext;
  }

  /* ---------- Phiên quét ---------- */
  function sessionSummary(session) {
    var s = session || {};
    var groups = s.groups || [];
    var findings = s.findings || [];
    var library = s.library || [];
    var disk = s.disk || [];
    var similar = s.similar || [];
    var compare = s.compare || [];
    return {
      groups: groups.length,
      groupFiles: groups.reduce(function (n, g) {
        return n + ((g.files || []).length);
      }, 0),
      reclaimable: groups.reduce(function (n, g) {
        return n + (Number(g.reclaimable_bytes) || 0);
      }, 0),
      findings: findings.length,
      libraryDirs: library.length,
      libraryBytes: library.reduce(function (n, e) {
        return n + (Number(e.size) || 0);
      }, 0),
      diskItems: disk.length,
      diskBytes: disk.reduce(function (n, e) {
        return n + (Number(e.size) || 0);
      }, 0),
      similarGroups: similar.length,
      similarImages: similar.reduce(function (n, g) {
        return n + ((g.files || []).length);
      }, 0),
      compareItems: compare.length,
      compareDuplicates: compare.filter(function (e) {
        return e.status === 'duplicate_in_b';
      }).length
    };
  }
  function compareSessions(previous, current) {
    var a = sessionSummary(previous);
    var b = sessionSummary(current);
    var diff = {};
    Object.keys(b).forEach(function (key) { diff[key] = b[key] - (a[key] || 0); });
    return { previous: a, current: b, diff: diff };
  }

  /* ---------- Ảnh gần giống (dHash) ---------- */
  function hammingDistance(hashA, hashB) {
    var a = BigInt('0x' + (hashA || '0'));
    var b = BigInt('0x' + (hashB || '0'));
    var x = a ^ b;
    var count = 0;
    while (x > 0n) {
      count += Number(x & 1n);
      x >>= 1n;
    }
    return count;
  }
  /* Gom ảnh có khoảng cách Hamming <= threshold bằng union-find. */
  function groupSimilarImages(images, threshold) {
    var list = images || [];
    var parent = list.map(function (_, i) { return i; });
    function find(i) {
      while (parent[i] !== i) { parent[i] = parent[parent[i]]; i = parent[i]; }
      return i;
    }
    for (var i = 0; i < list.length; i++) {
      for (var j = i + 1; j < list.length; j++) {
        if (hammingDistance(list[i].dhash, list[j].dhash) <= threshold) {
          var ri = find(i);
          var rj = find(j);
          if (ri !== rj) parent[rj] = ri;
        }
      }
    }
    var byRoot = {};
    list.forEach(function (image, index) {
      var rootIndex = find(index);
      if (!byRoot[rootIndex]) byRoot[rootIndex] = [];
      byRoot[rootIndex].push(image);
    });
    return Object.keys(byRoot)
      .map(function (key) { return byRoot[key]; })
      .filter(function (group) { return group.length >= 2; });
  }

  return {
    PRESET_PROFILES: PRESET_PROFILES,
    normalizeProfile: normalizeProfile,
    parseProfiles: parseProfiles,
    mergeRecentDirs: mergeRecentDirs,
    libraryTotals: libraryTotals,
    gitStatusLabel: gitStatusLabel,
    gitStatusClass: gitStatusClass,
    buildCsv: buildCsv,
    MODAL_LIST_LIMIT: MODAL_LIST_LIMIT,
    modalListModel: modalListModel,
    buildSelectedTxt: buildSelectedTxt,
    buildSelectedCsv: buildSelectedCsv,
    selectedExportFilename: selectedExportFilename,
    buildHtmlReport: buildHtmlReport,
    sessionSummary: sessionSummary,
    compareSessions: compareSessions,
    hammingDistance: hammingDistance,
    groupSimilarImages: groupSimilarImages
  };
});
