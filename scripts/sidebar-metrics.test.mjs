import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import vm from 'node:vm';
import { parseHTML } from 'linkedom';
import ts from 'typescript';

const source = await readFile(new URL('../src/app/sidebar-metrics.ts', import.meta.url), 'utf8');
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
});

test('sidebar keeps a single poll across renders and pauses while hidden or collapsed', async () => {
  const { document } = parseHTML('<html><body><div></div></body></html>');
  const exports = {};
  let timer, resolve, calls = 0;
  const invoke = command => {
    assert.equal(command, 'system_metrics');
    calls++;
    return new Promise(done => { resolve = done; });
  };
  vm.runInNewContext(outputText, {
    document, exports,
    window: {
      setTimeout(fn) { assert.equal(timer, undefined); timer = fn; return 1; },
      clearTimeout() { timer = undefined; },
    },
    require: () => ({ invoke, h: s => s, t: s => s }),
  });
  const metrics = new exports.SidebarMetrics();
  const root = document.querySelector('div');
  const values = () => [...root.querySelectorAll('div:not([hidden]) > strong')].map(node => node.textContent);
  metrics.mount(root);
  metrics.mount(root);
  assert.equal(calls, 1);
  resolve({ cpuPercent: 37.7, memoryUsed: 3 * 1024 ** 3, memoryTotal: 4 * 1024 ** 3,
    downloadBps: 1234000, uploadBps: 0, cpuTemperatureC: null, temperatureC: 25 });
  await new Promise(setImmediate);
  metrics.mount(root);
  assert.deepEqual(values(), ['38%', '75%', '1.2 MB/s', '0 B/s']);
  assert.equal(root.querySelector('[data-metric="temperature"]').hidden, true);
  assert.match(root.querySelector('[data-metric="memory"]').title, /3.0 \/ 4.0 GiB/);
  assert.equal(calls, 1);
  assert.equal(typeof timer, 'function');
  document.hidden = true;
  document.dispatchEvent(new document.defaultView.Event('visibilitychange'));
  assert.equal(timer, undefined);
  document.hidden = false;
  document.dispatchEvent(new document.defaultView.Event('visibilitychange'));
  assert.equal(calls, 2);
  metrics.mount(null);
  resolve(null);
  await new Promise(setImmediate);
  assert.equal(timer, undefined);
  metrics.mount(root);
  assert.equal(calls, 3);
  assert.deepEqual(values(), ['—', '—', '—', '—']);
  resolve({ cpuTemperatureC: 56.7, diskPercent: 61.8 });
  await new Promise(setImmediate);
  assert.equal(values()[2], '62%');
  assert.equal(values()[3], '57 °C');
  assert.equal(root.querySelectorAll('[data-metric] svg').length, 6);
});

test('turning off sidebar monitoring stops sampling and persists until re-enabled', async () => {
  const storage = new Map();
  let calls = 0, timer;
  function start() {
    const { document } = parseHTML('<html><body><div></div></body></html>');
    const exports = {};
    vm.runInNewContext(outputText, {
      document, exports,
      localStorage: {
        getItem: key => storage.get(key) ?? null,
        setItem: (key, value) => storage.set(key, value),
        removeItem: key => storage.delete(key),
      },
      window: {
        setTimeout(fn) { timer = fn; return 1; },
        clearTimeout() { timer = undefined; },
      },
      require: () => ({ invoke: async () => { calls++; return null; }, h: s => s, t: s => s }),
    });
    const metrics = new exports.SidebarMetrics();
    const root = document.querySelector('div');
    metrics.mount(root);
    return { metrics, root };
  }
  const first = start();
  assert.equal(first.metrics.visible, true);
  await new Promise(setImmediate);
  assert.equal(typeof timer, 'function');
  first.metrics.visible = false;
  assert.equal(timer, undefined);
  const restarted = start();
  assert.equal(restarted.metrics.visible, false);
  assert.equal(restarted.root.childElementCount, 0);
  assert.equal(calls, 1);
  restarted.metrics.visible = true;
  restarted.metrics.mount(restarted.root);
  assert.equal(calls, 2);
  assert.equal(storage.size, 0);
});
