'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const vl = require('../src/js/virtual-list.js');

test('computeRange basic viewport', () => {
  const r = vl.computeRange({ scrollTop: 0, viewportHeight: 340, rowHeight: 34, total: 100, overscan: 0 });
  assert.deepEqual(r, { start: 0, end: 10, offsetTop: 0, totalHeight: 3400 });
});

test('computeRange with overscan and scroll', () => {
  const r = vl.computeRange({ scrollTop: 340, viewportHeight: 340, rowHeight: 34, total: 100, overscan: 5 });
  assert.equal(r.start, 5);
  assert.equal(r.end, 25);
  assert.equal(r.offsetTop, 5 * 34);
  assert.equal(r.totalHeight, 3400);
});

test('computeRange total=0 is safe', () => {
  assert.deepEqual(
    vl.computeRange({ scrollTop: 500, viewportHeight: 600, rowHeight: 34, total: 0, overscan: 8 }),
    { start: 0, end: 0, offsetTop: 0, totalHeight: 0 }
  );
});

test('computeRange clamps at end and past end', () => {
  const total = 20;
  const r = vl.computeRange({ scrollTop: 20 * 34, viewportHeight: 340, rowHeight: 34, total, overscan: 5 });
  assert.equal(r.end, total);
  assert.ok(r.start < total);
  assert.ok(r.end - r.start <= 10 + 2 * 5);
  const r2 = vl.computeRange({ scrollTop: 999999, viewportHeight: 340, rowHeight: 34, total, overscan: 0 });
  assert.equal(r2.end, total);
  assert.equal(r2.start, 10);
});

test('computeRange negative scrollTop clamps to 0', () => {
  const r = vl.computeRange({ scrollTop: -100, viewportHeight: 340, rowHeight: 34, total: 50, overscan: 3 });
  assert.equal(r.start, 0);
  assert.equal(r.offsetTop, 0);
});

test('computeRange viewport taller than content', () => {
  const r = vl.computeRange({ scrollTop: 0, viewportHeight: 5000, rowHeight: 34, total: 7, overscan: 8 });
  assert.deepEqual(r, { start: 0, end: 7, offsetTop: 0, totalHeight: 238 });
});

test('computeRange 50,000 rows renders only a small window', () => {
  const total = 50000;
  const mid = vl.computeRange({ scrollTop: 25000 * 34, viewportHeight: 680, rowHeight: 34, total, overscan: 8 });
  assert.equal(mid.totalHeight, 50000 * 34);
  assert.equal(mid.start, 25000 - 8);
  assert.equal(mid.end, 25000 + 20 + 8);
  assert.ok(mid.end - mid.start < 100, 'window must stay small');
  assert.equal(mid.offsetTop, mid.start * 34);
  const tail = vl.computeRange({ scrollTop: total * 34, viewportHeight: 680, rowHeight: 34, total, overscan: 8 });
  assert.equal(tail.end, total);
  assert.ok(tail.end - tail.start < 100);
});

const groups = [
  { id: 'g1', files: [{ id: 'a', path: 'D:\\a.txt' }, { id: 'b', path: 'D:\\b.txt' }] },
  { id: 'g2', files: [{ path: 'D:\\c.txt' }] },
  { id: 'g3', files: [{ id: 'd', path: 'D:\\d.txt' }, { id: 'e', path: 'D:\\e.txt' }, { id: 'f', path: 'D:\\f.txt' }] }
];

test('flattenGroups row types, groupIndex and continuous fileIndex', () => {
  const rows = vl.flattenGroups(groups);
  assert.equal(rows.length, 3 + 6);
  assert.deepEqual(rows.map(r => r.type),
    ['group', 'file', 'file', 'group', 'file', 'group', 'file', 'file', 'file']);
  assert.deepEqual(rows.filter(r => r.type === 'file').map(r => r.fileIndex),
    [0, 1, 2, 3, 4, 5]);
  assert.deepEqual(rows.map(r => r.groupIndex), [0, 0, 0, 1, 1, 2, 2, 2, 2]);
  assert.equal(rows[1].file.id, 'a');
  assert.equal(rows[1].group.id, 'g1');
});

test('flattenGroups empty input', () => {
  assert.deepEqual(vl.flattenGroups([]), []);
  assert.deepEqual(vl.flattenGroups(null), []);
  assert.deepEqual(vl.flattenGroups([{ id: 'x', files: [] }]).length, 1);
});

test('fileIdsOf order matches fileIndex, id fallback to path', () => {
  assert.deepEqual(vl.fileIdsOf(groups), ['a', 'b', 'D:\\c.txt', 'd', 'e', 'f']);
  assert.deepEqual(vl.fileIdsOf([]), []);
});
