'use strict';
/* Display formatting helpers for Duplicate File Cleaner.
   Works in browser (window.DupFormat) and Node (module.exports).
   Pure functions only: never mutate the real path used for file ops. */
(function (root, factory) {
  var api = factory();
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  if (root) root.DupFormat = api;
})(typeof window !== 'undefined' ? window : null, function () {

  /* Bỏ tiền tố đường dẫn dài Windows khi hiển thị:
     \\?\D:\...  -> D:\...
     \\?\UNC\server\share\... -> \\server\share\... */
  function displayPath(path) {
    var p = String(path == null ? '' : path);
    if (p.slice(0, 8) === '\\\\?\\UNC\\') return '\\\\' + p.slice(8);
    if (p.slice(0, 4) === '\\\\?\\') return p.slice(4);
    return p;
  }

  /* Số nguyên với dấu chấm phân cách nghìn kiểu Việt Nam: 517302 -> 517.302 */
  function formatCount(n) {
    var v = Math.round(Number(n) || 0);
    var sign = v < 0 ? '-' : '';
    var digits = String(Math.abs(v));
    var out = '';
    while (digits.length > 3) {
      out = '.' + digits.slice(-3) + out;
      digits = digits.slice(0, -3);
    }
    return sign + digits + out;
  }

  /* Rút gọn đường dẫn ở giữa, giữ đầu (ổ đĩa/thư mục đầu) và cuối (tên file):
     D:\html\...\apis\datacatalog\index.d.ts */
  function shortenPathMiddle(path, maxLen) {
    var p = displayPath(path);
    var max = Math.max(12, Math.floor(Number(maxLen) || 72));
    if (p.length <= max) return p;
    var sep = p.indexOf('\\') >= 0 ? '\\' : '/';
    var tailBudget = Math.floor((max - 5) * 0.62);
    var headBudget = max - 5 - tailBudget;
    var head = p.slice(0, headBudget);
    var headCut = head.lastIndexOf(sep);
    if (headCut >= 2) head = head.slice(0, headCut);
    var tail = p.slice(p.length - tailBudget);
    var tailCut = tail.indexOf(sep);
    if (tailCut >= 0 && tailCut < tail.length - 1) tail = tail.slice(tailCut + 1);
    return head + sep + '…' + sep + tail;
  }

  /* Parse "d.ts, .log; *.map tmp" -> ["d.ts", "log", "map", "tmp"].
     Separators: comma, semicolon, whitespace, newline. Case-insensitive,
     deduped, leading "*." or "." stripped. Empty input -> []. */
  function parseExcludeExtensions(text) {
    var out = [];
    String(text == null ? '' : text).split(/[,;\s]+/).forEach(function (part) {
      var e = part.trim().toLowerCase();
      if (e.slice(0, 2) === '*.') e = e.slice(2);
      while (e.charAt(0) === '.') e = e.slice(1);
      if (e && out.indexOf(e) < 0) out.push(e);
    });
    return out;
  }

  /* Thư mục thư viện/cache/build mặc định bỏ qua ở mọi cấp, cả hai lượt
     quét. Không gồm tên phổ thông có thể chứa file thật (bin, obj,
     packages, dist, build, out, coverage, env, lib, deps, tmp, temp,
     release, debug) — người dùng tự thêm nếu muốn.
     Đồng bộ với DEFAULT_EXCLUDE_DIR_NAMES trong crates/dup-core/src/models.rs. */
  var DEFAULT_EXCLUDE_DIR_NAMES = [
    'node_modules', 'bower_components', '.next', '.nuxt', '.angular',
    '.svelte-kit', '.turbo', '.parcel-cache', '.vite',
    '__pycache__', '.venv', 'venv', '.tox', '.mypy_cache', '.pytest_cache',
    '.ruff_cache', '.eggs', 'site-packages',
    'target', '.gradle', 'vendor',
    '.git', '.svn', '.hg', '.idea', '.vs', '.cache', '.terraform',
    '.serverless',
    'Pods', 'DerivedData', '.dart_tool', '.pub-cache',
    'cmake-build-debug', 'cmake-build-release', 'CMakeFiles',
    'vcpkg_installed',
    '.build', '_build', '.stack-work'
  ];

  function defaultExcludeDirNamesText() {
    return DEFAULT_EXCLUDE_DIR_NAMES.join(', ');
  }

  /* Parse "node_modules, .git; vendor\\ target/" ->
     ["node_modules", ".git", "vendor", "target"].
     Separators: comma, semicolon, whitespace, newline. A pasted path
     keeps only its last segment. Case-insensitive dedupe, first casing
     kept. Empty input -> []. */
  function parseExcludeDirNames(text) {
    var out = [];
    var seen = {};
    String(text == null ? '' : text).split(/[,;\s]+/).forEach(function (part) {
      var name = part.trim().replace(/[\\/]+$/, '');
      var cut = Math.max(name.lastIndexOf('/'), name.lastIndexOf('\\'));
      if (cut >= 0) name = name.slice(cut + 1);
      if (!name || name === '.' || name === '..') return;
      var key = name.toLowerCase();
      if (!seen[key]) { seen[key] = true; out.push(name); }
    });
    return out;
  }

  return {
    displayPath: displayPath,
    formatCount: formatCount,
    shortenPathMiddle: shortenPathMiddle,
    parseExcludeExtensions: parseExcludeExtensions,
    DEFAULT_EXCLUDE_DIR_NAMES: DEFAULT_EXCLUDE_DIR_NAMES,
    defaultExcludeDirNamesText: defaultExcludeDirNamesText,
    parseExcludeDirNames: parseExcludeDirNames
  };
});
