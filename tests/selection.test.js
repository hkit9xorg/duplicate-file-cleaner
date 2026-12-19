'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const sel = require('../src/js/selection.js');

const ids = ['a', 'b', 'c', 'd', 'e'];

test('createState defaults', () => {
  const s = sel.createState();
  assert.equal(s.selectedIds.size, 0);
  assert.equal(s.checkedIds.size, 0);
  assert.equal(s.cutIds.size, 0);
  assert.equal(s.anchorIndex, -1);
  assert.equal(s.focusedIndex, -1);
});

test('plain click selects only one, sets anchor+focused', () => {
  const s = sel.createState();
  sel.click(s, ids, 2, {});
  assert.deepEqual([...s.selectedIds], ['c']);
  assert.equal(s.anchorIndex, 2);
  assert.equal(s.focusedIndex, 2);
  sel.click(s, ids, 4, {});
  assert.deepEqual([...s.selectedIds], ['e']);
  assert.equal(s.anchorIndex, 4);
});

test('ctrl click toggles and moves anchor', () => {
  const s = sel.createState();
  sel.click(s, ids, 0, {});
  sel.click(s, ids, 2, { ctrl: true });
  assert.deepEqual([...s.selectedIds].sort(), ['a', 'c']);
  assert.equal(s.anchorIndex, 2);
  assert.equal(s.focusedIndex, 2);
  sel.click(s, ids, 2, { ctrl: true });
  assert.deepEqual([...s.selectedIds], ['a']);
});

test('shift click selects range anchor..index, keeps anchor', () => {
  const s = sel.createState();
  sel.click(s, ids, 1, {});
  sel.click(s, ids, 4, { shift: true });
  assert.deepEqual([...s.selectedIds], ['b', 'c', 'd', 'e']);
  assert.equal(s.anchorIndex, 1);
  assert.equal(s.focusedIndex, 4);
  // shift ngược lên trên anchor
  sel.click(s, ids, 0, { shift: true });
  assert.deepEqual([...s.selectedIds], ['a', 'b']);
  assert.equal(s.anchorIndex, 1);
});

test('shift click without anchor behaves like plain click', () => {
  const s = sel.createState();
  sel.click(s, ids, 3, { shift: true });
  assert.deepEqual([...s.selectedIds], ['d']);
  assert.equal(s.anchorIndex, 3);
});

test('arrow move selects single new row and clamps', () => {
  const s = sel.createState();
  assert.equal(sel.move(s, ids, 1, {}), 0);
  assert.deepEqual([...s.selectedIds], ['a']);
  assert.equal(sel.move(s, ids, 1, {}), 1);
  assert.deepEqual([...s.selectedIds], ['b']);
  assert.equal(s.anchorIndex, 1);
  assert.equal(sel.move(s, ids, -5, {}), 0);
  sel.click(s, ids, 4, {});
  assert.equal(sel.move(s, ids, 1, {}), 4);
  assert.deepEqual([...s.selectedIds], ['e']);
});

test('shift+arrow extends range from anchor', () => {
  const s = sel.createState();
  sel.click(s, ids, 1, {});
  assert.equal(sel.move(s, ids, 1, { shift: true }), 2);
  assert.deepEqual([...s.selectedIds], ['b', 'c']);
  assert.equal(sel.move(s, ids, 1, { shift: true }), 3);
  assert.deepEqual([...s.selectedIds], ['b', 'c', 'd']);
  assert.equal(s.anchorIndex, 1);
  // thu hẹp lại khi đi ngược
  assert.equal(sel.move(s, ids, -1, { shift: true }), 2);
  assert.deepEqual([...s.selectedIds], ['b', 'c']);
  // qua phía bên kia anchor
  sel.move(s, ids, -1, { shift: true });
  sel.move(s, ids, -1, { shift: true });
  assert.deepEqual([...s.selectedIds], ['a', 'b']);
});

test('move on empty list returns -1', () => {
  const s = sel.createState();
  assert.equal(sel.move(s, [], 1, {}), -1);
  assert.equal(s.focusedIndex, -1);
});

test('selectAll / clearSelection keeps checkedIds', () => {
  const s = sel.createState();
  sel.toggleChecked(s, 'b');
  sel.selectAll(s, ids);
  assert.equal(s.selectedIds.size, 5);
  sel.clearSelection(s);
  assert.equal(s.selectedIds.size, 0);
  assert.deepEqual([...s.checkedIds], ['b']);
  assert.equal(s.focusedIndex, -1);
  assert.equal(s.anchorIndex, -1);
});

test('toggleChecked and setChecked', () => {
  const s = sel.createState();
  assert.equal(sel.toggleChecked(s, 'a'), true);
  assert.equal(sel.toggleChecked(s, 'a'), false);
  sel.setChecked(s, ['a', 'c'], true);
  assert.deepEqual([...s.checkedIds].sort(), ['a', 'c']);
  sel.setChecked(s, ['a'], false);
  assert.deepEqual([...s.checkedIds], ['c']);
});

const groups = [
  {
    id: 'g1',
    files: [
      { id: 'f1', path: 'D:\\Anh\\anh-cu.jpg', modified_ms: 1000 },
      { id: 'f2', path: 'D:\\Anh\\Sao luu\\anh-moi-hon.jpg', modified_ms: 3000 },
      { id: 'f3', path: 'D:\\a.jpg', modified_ms: 2000 }
    ]
  },
  {
    id: 'g2',
    files: [
      { path: 'D:\\Tai lieu\\bao-cao.docx', modified_ms: 500 },
      { path: 'D:\\Tai lieu\\ban sao\\bao-cao.docx', modified_ms: 900 }
    ]
  }
];

test('autoSelect keep-oldest checks all but oldest (id fallback = path)', () => {
  const r = sel.autoSelect(groups, 'keep-oldest');
  assert.deepEqual([...r].sort(), [
    'D:\\Tai lieu\\ban sao\\bao-cao.docx', 'f2', 'f3'
  ].sort());
});

test('autoSelect keep-newest', () => {
  const r = sel.autoSelect(groups, 'keep-newest');
  assert.deepEqual([...r].sort(), [
    'D:\\Tai lieu\\bao-cao.docx', 'f1', 'f3'
  ].sort());
});

test('autoSelect keep-shortest-path', () => {
  const r = sel.autoSelect(groups, 'keep-shortest-path');
  // g1 giữ D:\a.jpg (f3), g2 giữ path ngắn hơn
  assert.deepEqual([...r].sort(), [
    'D:\\Tai lieu\\ban sao\\bao-cao.docx', 'f1', 'f2'
  ].sort());
});

test('autoSelect none / empty', () => {
  assert.equal(sel.autoSelect(groups, 'none').size, 0);
  assert.equal(sel.autoSelect([], 'keep-oldest').size, 0);
  assert.equal(sel.autoSelect(null, 'keep-oldest').size, 0);
});

test('autoSelect never ticks sensitive files (by id or by path)', () => {
  // f2 nhạy cảm theo id, file g2 bản sao nhạy cảm theo path
  const sensitive = new Set(['f2', 'D:\\Tai lieu\\ban sao\\bao-cao.docx']);
  const r = sel.autoSelect(groups, 'keep-oldest', sensitive);
  assert.deepEqual([...r], ['f3']);
  // keep-newest: f1,f3 + g2 gốc; đánh dấu f1 nhạy cảm
  const r2 = sel.autoSelect(groups, 'keep-newest', new Set(['f1']));
  assert.ok(!r2.has('f1'));
  assert.ok(r2.has('f3'));
  // sensitive rỗng thì như cũ
  const r3 = sel.autoSelect(groups, 'keep-oldest', new Set());
  assert.equal(r3.size, 3);
});

test('fullySelectedGroups detects 100% selected groups', () => {
  assert.deepEqual(sel.fullySelectedGroups(groups, new Set(['f1', 'f2'])), []);
  const full = sel.fullySelectedGroups(groups, new Set(['f1', 'f2', 'f3']));
  assert.equal(full.length, 1);
  assert.equal(full[0].id, 'g1');
  const both = sel.fullySelectedGroups(groups, new Set([
    'f1', 'f2', 'f3', 'D:\\Tai lieu\\bao-cao.docx', 'D:\\Tai lieu\\ban sao\\bao-cao.docx'
  ]));
  assert.equal(both.length, 2);
  assert.deepEqual(sel.fullySelectedGroups(groups, new Set()), []);
  assert.deepEqual(sel.fullySelectedGroups([], new Set(['x'])), []);
});

test('autoSelect keep-longest-path, tie keeps newest, sensitive protected', () => {
  const r = sel.autoSelect(groups, 'keep-longest-path');
  // g1 giữ f2 (đường dẫn dài nhất), g2 giữ bản sao (dài hơn)
  assert.deepEqual([...r].sort(), [
    'D:\\Tai lieu\\bao-cao.docx', 'f1', 'f3'
  ].sort());
  // Hòa độ dài: giữ file mới nhất
  const tie = [{
    files: [
      { id: 'a', path: 'D:\\x\\file.txt', modified_ms: 100 },
      { id: 'b', path: 'E:\\y\\file.txt', modified_ms: 200 },
      { id: 'c', path: 'F:\\z\\file.txt', modified_ms: 200 }
    ]
  }];
  assert.deepEqual([...sel.autoSelect(tie, 'keep-longest-path')].sort(), ['a', 'c']);
  // File nhạy cảm không bị tick dù không phải bản giữ
  const guarded = sel.autoSelect(groups, 'keep-longest-path', new Set(['f1']));
  assert.ok(!guarded.has('f1'));
  assert.ok(guarded.has('f3'));
});
