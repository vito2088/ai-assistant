import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import vm from 'node:vm';
import { parseHTML } from 'linkedom';
import ts from 'typescript';

const source = await readFile(new URL('../src/features/file-manager/recycle-bin.ts', import.meta.url), 'utf8');
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
});
const tick = () => new Promise(resolve => setImmediate(resolve));
const item = { id: 'first', name: '<img src=x>', directory: false, deletedAt: 1700000000000, originalLocation: 'D:\\Work', size: 10 };

function setup(api) {
  const { document, Event } = parseHTML('<html><body></body></html>');
  const exports = {};
  const t = (key, args = []) => key.replace(/\{(\d+)\}/g, (_, n) => args[n]);
  const require = () => ({
    ...api, t, h: t, getLocale: () => 'zh-CN', svgIcon: () => '', fileSize: String,
    escapeHtml: value => value.replaceAll('<', '&lt;').replaceAll('"', '&quot;'),
  });
  vm.runInNewContext(outputText, { exports, document, require });
  const messages = [], refreshed = [];
  const view = new exports.RecycleBinView(message => messages.push(message), directory => refreshed.push(directory));
  view.mount(document.body);
  const query = selector => document.querySelector(selector);
  return {
    query, messages, refreshed, empty: query('[data-bin="empty"]'),
    filter(value) {
      query('input').value = value;
      query('input').dispatchEvent(new Event('input', { bubbles: true }));
    },
  };
}

test('recycle bin blocks filtered and duplicate empty requests and reloads after Windows confirmation', async () => {
  let items = [item], finish, calls = 0;
  const { query, empty, filter } = setup({
    listRecycleBin: async () => items,
    emptyRecycleBin: () => new Promise(resolve => { calls++; finish = resolve; }),
  });
  assert.ok(empty.disabled);
  await tick();
  assert.equal(query('tbody td').textContent, item.name);
  assert.equal(query('img'), null);
  filter('img');
  assert.ok(empty.disabled);
  filter('');
  empty.click();
  empty.click();
  assert.equal(calls, 1);
  finish(); // User cancels in Windows.
  await tick();
  assert.ok(query('tbody'));
  assert.equal(empty.disabled, false);
  empty.click();
  items = [];
  finish();
  await tick();
  assert.ok(empty.disabled);
  assert.equal(query('.files-empty').textContent, '回收站为空');
});

test('restore targets the selected version even under a filter and refreshes the original folder', async () => {
  const second = { ...item, id: 'second', deletedAt: item.deletedAt + 1 };
  let items = [{ ...item, name: 'hidden' }, item, second];
  const calls = [];
  const { query, refreshed, messages, filter } = setup({
    listRecycleBin: async () => items,
    restoreRecycledItem: async id => {
      calls.push(id);
      items = items.filter(row => row.id !== id);
    },
  });
  await tick();
  filter('img');
  const button = query('[data-id="second"]');
  button.click();
  button.click();
  await tick();
  assert.deepEqual(calls, ['second']);
  assert.deepEqual(refreshed, [item.originalLocation]);
  assert.match(messages[0], /已还原/);
  assert.equal(query('input').value, 'img');
  assert.ok(query('[data-id="first"]'));
  assert.equal(query('[data-id="second"]'), null);
});

test('cancelled or stale restores do not report success and an unidentified item cannot be restored', async () => {
  let stale = false;
  const { query, messages, refreshed } = setup({
    listRecycleBin: async () => stale ? [] : [item, { ...item, id: null }],
    restoreRecycledItem: async () => { if (stale) throw '该项目已不在回收站中'; },
  });
  await tick();
  assert.ok(query('[data-id=""]').disabled);
  query('[data-id="first"]').click();
  await tick();
  assert.deepEqual(messages, []);
  stale = true;
  query('[data-id="first"]').click();
  await tick();
  assert.match(messages[0], /已不在回收站/);
  assert.deepEqual(refreshed, []);
  assert.equal(query('tbody'), null);
});

test('a failed empty is reported and a failed reload disables destructive actions', async () => {
  let reads = 0;
  const { query, empty, messages } = setup({
    listRecycleBin: async () => { if (reads++) throw 'read error'; return [item]; },
    emptyRecycleBin: async () => { throw 'empty error'; },
  });
  await tick();
  empty.click();
  await tick();
  assert.match(messages[0], /empty error/);
  assert.match(query('.files-status').textContent, /read error/);
  assert.ok(empty.disabled);
  assert.equal(query('tbody'), null);
});
