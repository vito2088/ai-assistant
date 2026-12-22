import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import vm from 'node:vm';
import { parseHTML } from 'linkedom';
import ts from 'typescript';

const source = await readFile(new URL('../src/features/tools/disk-cleanup.ts', import.meta.url), 'utf8');
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
});

function setup(invoke, confirm) {
  const window = parseHTML('<html><body></body></html>');
  const exports = {};
  const t = (key, values = []) => key.replace(/\{(\d+)\}/g, (_, index) => String(values[index]));
  const i18n = { escapeHtml: value => value.replaceAll('<', '&lt;').replaceAll('"', '&quot;'), getLocale: () => 'zh-CN', t, h: t };
  vm.runInNewContext(outputText, {
    exports,
    crypto: { randomUUID: () => 'request-one' },
    HTMLInputElement: window.HTMLInputElement,
    HTMLSelectElement: window.HTMLSelectElement,
    require: () => ({ invoke, confirm, ...i18n }),
  });
  const refresh = () => {
    window.document.body.innerHTML = cleanup.view();
    cleanup.mount(window.document.querySelector('[data-disk-cleanup]'));
  };
  const cleanup = new exports.DiskCleanup(refresh);
  return { cleanup, document: window.document, action: (name, dataset = {}) => cleanup.action(name, { dataset }) };
}

const drives = [
  { id: 'D:', system: false, totalBytes: 10_000, freeBytes: 5_000, recycleBytes: null },
  { id: 'C:', system: true, totalBytes: 10_000, freeBytes: 1_000, recycleBytes: 0 },
];
const scan = { files: [{ id: 7, category: 'temporary', path: '<temp>.tmp', bytes: 512, modifiedMs: 0 }], unreadable: 0, truncated: false };

test('defaults to the system disk and sends only selected file ids after confirmation', async () => {
  const calls = [];
  let decide;
  const view = setup(async (name, args) => {
    calls.push({ name, args });
    if (name === 'disk_cleanup_drives') return drives;
    if (name === 'disk_cleanup_scan') return scan;
    if (name === 'disk_cleanup_remove') return { removed: 1, removedBytes: 512, skipped: 0, failed: 0, issues: [], freeBefore: 1000, freeAfter: 1512 };
  }, () => new Promise(resolve => { decide = resolve; }));
  await view.cleanup.open();
  await view.action('tool-disk-scan');
  assert.equal(calls.find(call => call.name === 'disk_cleanup_scan').args.drive, 'C:');
  assert.equal(view.document.querySelector('[data-action="tool-disk-remove"]').disabled, true);
  const file = view.document.querySelector('[data-disk-file]');
  assert.equal(file.hasAttribute('checked'), false);
  assert.match(view.cleanup.view(), /&lt;temp>/);
  file.checked = true;
  view.document.querySelector('[data-disk-cleanup]').onchange({ target: file });
  assert.equal(view.document.querySelector('[data-action="tool-disk-remove"]').disabled, false);
  let pending = view.action('tool-disk-remove');
  assert.ok(!calls.some(call => call.name === 'disk_cleanup_remove'));
  decide(false);
  await pending;
  assert.ok(!calls.some(call => call.name === 'disk_cleanup_remove'));
  pending = view.action('tool-disk-remove');
  decide(true);
  await pending;
  const removal = calls.find(call => call.name === 'disk_cleanup_remove');
  assert.equal(removal.args.request, 'request-one');
  assert.deepEqual(Array.from(removal.args.ids), [7]);
  assert.match(view.cleanup.view(), /已删除 1 项/);
});

test('discarding a scan also discards a late result', async () => {
  let complete;
  const calls = [];
  const view = setup(async (name, args) => {
    calls.push({ name, args });
    if (name === 'disk_cleanup_drives') return drives;
    if (name === 'disk_cleanup_scan') return new Promise(resolve => { complete = resolve; });
  }, () => { throw new Error('A canceled scan cannot offer deletion'); });
  await view.cleanup.open();
  const scanning = view.action('tool-disk-scan');
  assert.match(view.cleanup.view(), /正在扫描/);
  await view.action('tool-disk-cancel');
  assert.equal(calls.at(-1).args.request, 'request-one');
  complete(scan);
  await scanning;
  await view.action('tool-disk-remove');
  assert.doesNotMatch(view.cleanup.view(), /data-disk-file=/);
  assert.ok(!calls.some(call => call.name === 'disk_cleanup_remove'));
});

test('category selection and filtering preserve selection without selecting other caches', async () => {
  const files = [
    ...scan.files,
    { id: 8, category: 'chrome', path: 'Chrome entry', bytes: 1024, modifiedMs: 0 },
    { id: 9, category: 'chrome', path: 'Chrome entry 2', bytes: 4096, modifiedMs: 0 },
    { id: 10, category: 'edge', path: 'Edge entry', bytes: 8192, modifiedMs: 0 },
  ];
  let removed;
  let confirmation;
  const view = setup(async (name, args) => {
    if (name === 'disk_cleanup_drives') return drives;
    if (name === 'disk_cleanup_scan') return { ...scan, files };
    if (name === 'disk_cleanup_remove') {
      removed = args;
      return { removed: 2, removedBytes: 5120, skipped: 0, failed: 0, issues: [], freeBefore: null, freeAfter: null };
    }
  }, async message => { confirmation = message; return true; });
  await view.cleanup.open();
  await view.action('tool-disk-scan');
  const group = view.document.querySelector('[data-disk-category="chrome"]');
  assert.equal(group.checked, false);
  group.checked = true;
  view.document.querySelector('[data-disk-cleanup]').onchange({ target: group });
  assert.equal(view.document.querySelector('[data-disk-file="10"]').checked, false);
  await view.action('tool-disk-filter', { category: 'edge' });
  assert.equal(view.document.querySelectorAll('[data-disk-file]').length, 1);
  await view.action('tool-disk-remove');
  assert.match(confirmation, /Chrome 缓存/);
  assert.deepEqual(Array.from(removed.ids), [8, 9]);
});

test('agent caches and diagnostic logs can be selected separately', async () => {
  const files = [
    { id: 1, category: 'codexCache', path: 'Cache/data', bytes: 512, modifiedMs: 0 },
    { id: 2, category: 'codexLogs', path: 'log/codex-tui.log', bytes: 256, modifiedMs: 0 },
    { id: 3, category: 'claudeCodeCache', path: 'cache/changelog.md', bytes: 512, modifiedMs: 0 },
    { id: 4, category: 'claudeCodeLogs', path: 'debug/archive.txt', bytes: 128, modifiedMs: 0 },
  ];
  let selectedIds;
  const view = setup(async (name, args) => {
    if (name === 'disk_cleanup_drives') return drives;
    if (name === 'disk_cleanup_scan') return { ...scan, files };
    if (name === 'disk_cleanup_remove') {
      selectedIds = Array.from(args.ids);
      return { removed: 1, removedBytes: 512, skipped: 0, failed: 0, issues: [], freeBefore: null, freeAfter: null };
    }
  }, async message => {
    assert.match(message, /Codex 缓存/);
    assert.doesNotMatch(message, /诊断日志|Claude Code/);
    return true;
  });
  await view.cleanup.open();
  await view.action('tool-disk-scan');
  assert.match(view.cleanup.view(), /最近 7 天的诊断日志会保留/);
  const group = view.document.querySelector('[data-disk-category="codexCache"]');
  assert.equal(group.checked, false);
  group.checked = true;
  view.document.querySelector('[data-disk-cleanup]').onchange({ target: group });
  await view.action('tool-disk-remove');
  assert.deepEqual(selectedIds, [1]);
});

test('large file review requires individual selection and includes only selected paths in confirmation', async () => {
  let prompt;
  const view = setup(async (command, args) => {
    if (command === 'disk_cleanup_drives') return drives;
    if (command === 'disk_cleanup_scan') {
      assert.equal(args.largeFiles, true);
      return { ...scan, files: ['clip.mp4', 'archive.zip'].map((path, id) =>
        ({ id, category: 'largeFiles', modifiedMs: 0, path, bytes: 120 * 1024 ** 2 })) };
    }
    assert.fail(command);
  }, async message => { prompt = message; return false; });
  await view.cleanup.open();
  await view.action('tool-disk-large');
  assert.equal(view.document.querySelector('[data-disk-category], [data-disk-page-select]'), null);
  const target = view.document.querySelector('[data-disk-file="1"]');
  assert.equal(target.checked, false);
  target.checked = true;
  view.document.querySelector('[data-disk-cleanup]').onchange({ target });
  await view.action('tool-disk-remove');
  assert.match(prompt, /archive.zip/);
  assert.doesNotMatch(prompt, /clip.mp4/);
});
