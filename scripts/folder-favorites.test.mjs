import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import vm from 'node:vm';
import { parseHTML } from 'linkedom';
import ts from 'typescript';

const modules = [];
for (const name of ['../../shared/workspace-tabs', 'folder-favorites', 'file-view', 'directory-navigation', 'folder-view', 'file-manager']) {
  const source = await readFile(new URL(`../src/features/file-manager/${name}.ts`, import.meta.url), 'utf8');
  modules.push(ts.transpileModule(source, {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  }).outputText);
}

function setup(store = new Map()) {
  const { document, Event } = parseHTML('<html><body><main></main></body></html>');
  const create = document.createElement.bind(document);
  document.createElement = tag => {
    const element = create(tag);
    if (tag === 'dialog') {
      element.showModal = () => element.setAttribute('open', '');
      element.close = () => element.dispatchEvent(new Event('close'));
    }
    return element;
  };
  const localStorage = {
    getItem: key => store.get(key),
    setItem: (key, value) => store.set(key, value),
  };
  const api = {
    getLocale: () => 'zh-CN', t: s => s, h: s => s, svgIcon: () => '<svg/>',
    escapeHtml: s => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('"', '&quot;'),
    locationOptions: () => [], supportsRecycle: () => false,
    FileMenu: class { dismiss() {} },
    FileLocationPicker: class { update() {} },
    FileOperations: class {},
    RecycleBinView: class { mount(host) { host.innerHTML = '<div class="recycle"></div>'; } },
    listLocations: async () => ({ volumes: [], downloads: 'C:/Downloads' }),
    FileSelection: class { clear() {} render() {} },
    listDirectory: async path => ({ path, entries: [] }),
  };
  for (const code of modules) {
    const exports = {};
    vm.runInNewContext(code, { document, exports, localStorage, navigator: { userAgent: 'Windows' }, require: () => api });
    Object.assign(api, exports);
  }
  const manager = new api.FileManager(assert.fail, assert.fail);
  const favorites = manager.favorites;
  const find = selector => document.querySelector(selector);
  const folder = async path => {
    // LinkeDOM exposes the select value as read-only.
    Object.defineProperty(document.defaultView.HTMLSelectElement.prototype, 'value', { writable: true, configurable: true });
    manager.openDirectory(path);
    manager.mount(find('main'));
    await new Promise(setImmediate);
    return manager.tabs.active;
  };
  return { favorites, find, store, folder, Event };
}

test('favorite folders persist and open in the active tab, clearing the old filter', async () => {
  const { find, folder, favorites, store } = setup();
  await folder('D:\\Docs & Notes');
  find('[data-files="favorite"]').click();
  assert.equal(favorites.has('d:/docs & notes/'), true);
  const next = setup(store);
  const view = await next.folder('C:\\Projects');
  const sidebar = next.find('.workspace-secondary');
  assert.ok(sidebar.querySelector('.workspace-tabs-pinned + .files-favorites + .workspace-tabs-heading'));
  assert.equal(next.find('.files-page .files-favorites'), null);
  const input = next.find('#files-filter');
  input.value = 'old';
  input.dispatchEvent(new next.Event('input', { bubbles: true }));
  next.find('[data-files="visit-favorite"]').click();
  await new Promise(setImmediate);
  assert.equal(view.location, 'D:\\Docs & Notes');
  assert.equal(input.value, '');
  assert.equal(next.find('[aria-current="location"]').title, view.location);
  next.find('[data-files="favorite"]').click();
  assert.equal(next.find('.files-favorites').hidden, true);
  assert.equal(setup(store).favorites.has('D:\\Docs & Notes'), false);
});

test('favorites remain accessible in the recycle bin and open a regular folder tab', async () => {
  const { find, folder, favorites } = setup();
  favorites.toggle('D:/Pinned');
  await folder('C:/Projects');
  find('[data-tab-action="recycle-bin"]').click();
  assert.ok(find('.recycle'));
  find('.files-favorites [data-files="visit-favorite"]').click();
  await new Promise(setImmediate);
  assert.equal(find('#files-address').value, 'D:/Pinned');
  assert.equal(find('.workspace-tab-list').children.length, 2);
  find('[data-tab-action="recycle-bin"]').click();
  assert.ok(find('.recycle'));
});

test('managing favorites keeps aliases separate from paths and supports reorder, cancel and removal', async () => {
  const { find, folder, favorites, Event, store } = setup();
  favorites.toggle('C:\\First');
  favorites.toggle('D:\\Second');
  await folder('C:\\First');
  const manage = () => find('[data-files="manage-favorites"]').click();
  const save = () => find('dialog form').dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
  manage();
  find('[data-remove]').click();
  find('[data-cancel]').click();
  assert.equal(favorites.has('C:\\First'), true);
  manage();
  const field = find('dialog input');
  field.setCustomValidity = () => {};
  field.value = 'My alias';
  field.dispatchEvent(new Event('input', { bubbles: true }));
  find('[data-move="1"]').click();
  save();
  const links = find('.files-favorite-links').children;
  assert.equal(links[0].dataset.path, 'D:\\Second');
  assert.equal(links[1].querySelector('span').textContent, 'My alias');
  assert.equal(links[1].dataset.path, 'C:\\First');
  manage();
  find('[data-remove]').click();
  save();
  const restored = setup(store).favorites;
  assert.equal(restored.has('D:\\Second'), false);
  assert.equal(restored.has('C:\\First'), true);
});
