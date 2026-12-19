'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const tools = require('../src/js/tools.js');

test('preset profiles exist and whole-drive disables library pruning', () => {
  const names = tools.PRESET_PROFILES.map((p) => p.name);
  assert.deepEqual(names, ['Code IT', 'Tài liệu', 'Ảnh + Video', 'Toàn bộ ổ']);
  const whole = tools.PRESET_PROFILES.find((p) => p.id === 'preset-whole-drive');
  assert.equal(whole.config.skipLibraryDirs, false);
  const code = tools.PRESET_PROFILES.find((p) => p.id === 'preset-code-it');
  assert.equal(code.config.skipLibraryDirs, true);
  assert.equal(code.config.sensApiKey, true);
});

test('parseProfiles tolerates junk and normalizes', () => {
  assert.deepEqual(tools.parseProfiles('not json'), []);
  assert.deepEqual(tools.parseProfiles('{"a":1}'), []);
  const list = tools.parseProfiles(JSON.stringify([
    { name: ' Của tôi ', includeDirs: ['D:\\Code'], config: { fileType: 'all' } },
    { name: '' },
    null
  ]));
  assert.equal(list.length, 1);
  assert.equal(list[0].name, 'Của tôi');
  assert.deepEqual(list[0].includeDirs, ['D:\\Code']);
});

test('mergeRecentDirs dedupes case-insensitively and caps', () => {
  assert.deepEqual(
    tools.mergeRecentDirs(['D:\\Old', 'D:\\Code'], ['d:\\code', 'E:\\New'], 3),
    ['d:\\code', 'E:\\New', 'D:\\Old']);
  assert.equal(tools.mergeRecentDirs([], ['a', 'b', 'c'], 2).length, 2);
});

test('libraryTotals groups by kind sorted by bytes', () => {
  const totals = tools.libraryTotals([
    { kind: 'node_modules', size: 100, file_count: 5 },
    { kind: 'target', size: 300, file_count: 2 },
    { kind: 'node_modules', size: 50, file_count: 1 }
  ]);
  assert.equal(totals.totalBytes, 450);
  assert.equal(totals.totalFiles, 8);
  assert.equal(totals.kinds[0].kind, 'target');
  assert.equal(totals.kinds[1].count, 2);
  assert.equal(totals.kinds[1].bytes, 150);
});

test('git labels cover every status', () => {
  assert.equal(tools.gitStatusLabel('tracked'), 'Đang bị Git theo dõi');
  assert.equal(tools.gitStatusLabel('ignored'), 'Đã được .gitignore che');
  assert.equal(tools.gitStatusLabel('untracked'), 'Chưa theo dõi, chưa che');
  assert.equal(tools.gitStatusLabel('no_repo'), 'Không thuộc repo');
  assert.equal(tools.gitStatusLabel('whatever'), 'Không kiểm tra được Git');
  assert.equal(tools.gitStatusClass('tracked'), 'git-tracked');
});

test('buildCsv has BOM, quotes commas and quotes', () => {
  const csv = tools.buildCsv([
    ['Tên', 'Đường dẫn'],
    ['a,b.txt', 'D:\\x "y"\\a,b.txt'],
    ['thường', 'D:\\ok.txt']
  ]);
  assert.ok(csv.startsWith('\ufeff'));
  assert.ok(csv.includes('"a,b.txt","D:\\x ""y""\\a,b.txt"'));
  assert.ok(csv.endsWith('\r\n'));
});

test('buildHtmlReport escapes content', () => {
  const html = tools.buildHtmlReport('Báo <cáo>', ['Tên'], [['<script>']], '18/12/2026');
  assert.ok(html.includes('Báo &lt;cáo&gt;'));
  assert.ok(html.includes('&lt;script&gt;'));
  assert.ok(!html.includes('<script>'));
});

test('session summary and comparison diffs', () => {
  const prev = {
    groups: [{ files: [{}, {}], reclaimable_bytes: 100 }],
    findings: [{}], library: [{ size: 50 }], disk: []
  };
  const curr = {
    groups: [{ files: [{}, {}, {}], reclaimable_bytes: 250 }],
    findings: [{}, {}], library: [], disk: [{ size: 10 }],
    similar: [{ files: [{}, {}] }],
    compare: [{ status: 'duplicate_in_b' }, { status: 'only_a' }]
  };
  const cmp = tools.compareSessions(prev, curr);
  assert.equal(cmp.current.groupFiles, 3);
  assert.equal(cmp.diff.reclaimable, 150);
  assert.equal(cmp.diff.findings, 1);
  assert.equal(cmp.diff.libraryBytes, -50);
  assert.equal(cmp.current.similarGroups, 1);
  assert.equal(cmp.current.similarImages, 2);
  assert.equal(cmp.current.compareItems, 2);
  assert.equal(cmp.current.compareDuplicates, 1);
});

test('hamming distance and similar image grouping', () => {
  assert.equal(tools.hammingDistance('0000000000000000', '0000000000000000'), 0);
  assert.equal(tools.hammingDistance('ffffffffffffffff', '0000000000000000'), 64);
  assert.equal(tools.hammingDistance('8000000000000000', '0000000000000000'), 1);
  const groups = tools.groupSimilarImages([
    { path: 'a.jpg', dhash: '0000000000000000' },
    { path: 'b.jpg', dhash: '0000000000000003' },
    { path: 'c.jpg', dhash: 'ffffffffffffffff' },
    { path: 'd.jpg', dhash: 'fffffffffffffffe' }
  ], 4);
  assert.equal(groups.length, 2);
  assert.deepEqual(groups.map((g) => g.length).sort(), [2, 2]);
});

test('modalListModel caps rendered rows and reports hidden count', () => {
  const items = Array.from({ length: 1200 }, (_, i) => ({ path: 'D:\\f' + i }));
  const model = tools.modalListModel(items);
  assert.equal(model.total, 1200);
  assert.equal(model.shown, tools.MODAL_LIST_LIMIT);
  assert.equal(model.hidden, 1200 - tools.MODAL_LIST_LIMIT);
  assert.equal(model.items.length, tools.MODAL_LIST_LIMIT);
  const small = tools.modalListModel(items.slice(0, 3));
  assert.equal(small.hidden, 0);
  assert.equal(small.shown, 3);
  assert.equal(tools.modalListModel(null).total, 0);
});

test('buildSelectedTxt one path per line, empty stays empty', () => {
  assert.equal(
    tools.buildSelectedTxt([{ path: 'D:\\a.txt' }, { path: 'E:\\b, c.txt' }]),
    'D:\\a.txt\r\nE:\\b, c.txt\r\n');
  assert.equal(tools.buildSelectedTxt([]), '');
});

test('buildSelectedCsv has BOM, header and escapes commas/quotes/newlines', () => {
  const csv = tools.buildSelectedCsv([
    {
      path: 'D:\\Tài liệu\\báo cáo, bản "cuối".docx',
      name: 'báo cáo, bản "cuối".docx', size: 1234, sizeText: '1,21 KB',
      modifiedText: '19/12/2026 09:30', status: 'Nhóm trùng 1 · Nhạy cảm'
    },
    {
      path: 'E:\\dòng\nmới.txt', name: 'dòng\nmới.txt', size: 0,
      sizeText: '0 B', modifiedText: '—', status: ''
    }
  ]);
  assert.ok(csv.startsWith('\ufeffĐường dẫn,Tên file,Dung lượng (byte)'));
  assert.ok(csv.includes('"D:\\Tài liệu\\báo cáo, bản ""cuối"".docx"'));
  assert.ok(csv.includes('"E:\\dòng\nmới.txt"'));
  assert.ok(csv.includes('Nhóm trùng 1 · Nhạy cảm'));
});

test('selectedExportFilename carries date and time', () => {
  const d = new Date(2026, 11, 19, 9, 30);
  assert.equal(tools.selectedExportFilename(d, 'csv'),
    'danh-sach-da-chon-20261219-0930.csv');
  assert.equal(tools.selectedExportFilename(d, 'txt'),
    'danh-sach-da-chon-20261219-0930.txt');
});
