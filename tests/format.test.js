'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fmt = require('../src/js/format.js');

test('displayPath strips extended-length prefix', () => {
  assert.equal(
    fmt.displayPath('\\\\?\\D:\\html\\fintrack\\index.d.ts'),
    'D:\\html\\fintrack\\index.d.ts');
  assert.equal(fmt.displayPath('D:\\html\\index.d.ts'), 'D:\\html\\index.d.ts');
  assert.equal(fmt.displayPath(''), '');
  assert.equal(fmt.displayPath(null), '');
});

test('displayPath strips UNC extended-length prefix', () => {
  assert.equal(
    fmt.displayPath('\\\\?\\UNC\\server\\share\\file.txt'),
    '\\\\server\\share\\file.txt');
});

test('formatCount uses Vietnamese thousand separators', () => {
  assert.equal(fmt.formatCount(0), '0');
  assert.equal(fmt.formatCount(719), '719');
  assert.equal(fmt.formatCount(18025), '18.025');
  assert.equal(fmt.formatCount(517302), '517.302');
  assert.equal(fmt.formatCount(1234567890), '1.234.567.890');
  assert.equal(fmt.formatCount(-1234), '-1.234');
  assert.equal(fmt.formatCount(undefined), '0');
});

test('shortenPathMiddle keeps head and file name, drops prefix', () => {
  const long = '\\\\?\\D:\\html\\fintrack\\node_modules\\googleapis\\build\\src\\apis\\datacatalog\\index.d.ts';
  const short = fmt.shortenPathMiddle(long, 48);
  assert.ok(short.length <= 48, short);
  assert.ok(short.startsWith('D:'), short);
  assert.ok(short.endsWith('index.d.ts'), short);
  assert.ok(short.includes('…'), short);
  assert.ok(!short.includes('\\\\?\\'), short);
});

test('parseExcludeExtensions separators, prefixes, case, dedupe', () => {
  assert.deepEqual(fmt.parseExcludeExtensions(''), []);
  assert.deepEqual(fmt.parseExcludeExtensions('  , ; '), []);
  assert.deepEqual(
    fmt.parseExcludeExtensions('d.ts, .log; *.MAP tmp\nLOG'),
    ['d.ts', 'log', 'map', 'tmp']);
  assert.deepEqual(fmt.parseExcludeExtensions('*.d.ts'), ['d.ts']);
});

test('shortenPathMiddle leaves short paths untouched', () => {
  assert.equal(fmt.shortenPathMiddle('D:\\a\\b.txt', 72), 'D:\\a\\b.txt');
  assert.equal(fmt.shortenPathMiddle('\\\\?\\D:\\a\\b.txt', 72), 'D:\\a\\b.txt');
});
