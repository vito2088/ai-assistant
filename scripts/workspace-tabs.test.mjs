import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import vm from 'node:vm';
import { parseHTML } from 'linkedom';
import ts from 'typescript';

const source = await readFile(new URL('../src/shared/workspace-tabs.ts', import.meta.url), 'utf8');
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
});

function setup() {
  const { document } = parseHTML('<html><body><nav></nav></body></html>');
  const exports = {};
  vm.runInNewContext(outputText, {
    document, exports,
    require: () => ({
      escapeHtml: text => text,
      t: (key, values = []) => key.replace('{0}', values[0]),
      svgIcon: () => '<svg></svg>',
    }),
  });
  const { WorkspaceTabs, tabList } = exports;
  const tabs = new WorkspaceTabs();
  const nav = document.querySelector('nav');
  const render = () => tabList(nav, tabs, {
    label: 'Tabs', add: 'New tab', icon: 'globe', describe: item => item,
  });
  return { tabs, nav, render };
}

test('document title updates and popups leave the original close button attached', () => {
  const { tabs, nav, render } = setup();
  const title = { name: 'Loading', detail: 'https://example.com/' };
  const id = tabs.add(() => title);
  render();
  const close = nav.querySelector(`[data-tab-action="close"][data-tab-id="${id}"]`);
  title.name = 'Loaded';
  render();
  tabs.add(() => ({ name: 'Popup' }));
  render();

  assert.ok(close.isConnected);
  assert.equal(nav.querySelector(`[data-tab-action="close"][data-tab-id="${id}"]`), close);
  assert.equal(close.getAttribute('aria-label'), '关闭Loaded');
  tabs.close(id);
  render();
  assert.equal(close.isConnected, false);
  assert.equal(nav.querySelector('.workspace-tab-select span').textContent, 'Popup');
});
