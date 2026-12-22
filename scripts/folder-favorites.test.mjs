import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import vm from 'node:vm';
import { parseHTML } from 'linkedom';
import ts from 'typescript';

const modules = [];
for (const name of ['../../shared/workspace-tabs', 'folder-favorites', 'file-view', 'directory-navigation', 'file-selection', 'paste-conflicts', 'file-operations', 'file-menu', 'folder-view', 'file-manager']) {
  const source = await readFile(new URL(`../src/features/file-manager/${name}.ts`, import.meta.url), 'utf8');
  modules.push(ts.transpileModule(source, {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  }).outputText);
}

function setup(store = new Map(), notify = assert.fail, clipboard = {}) {
  const { document, Event } = parseHTML('<html><body><main></main></body></html>');
  const create = document.createElement.bind(document);
  document.createElement = tag => {
    const element = create(tag);
    if (tag === 'div') {
      const matches = element.matches.bind(element);
      let open = false;
      element.matches = selector => selector === ':popover-open' ? open : matches(selector);
      element.showPopover = () => { open = true; };
      element.hidePopover = () => { open = false; };
    }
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
    locationOptions: () => [], fileIcon: () => '',
    previewFormat: () => null,
    FileLocationPicker: class { update() {} },
    RecycleBinView: class { mount(host) { host.innerHTML = '<div class="recycle"></div>'; } },
    listLocations: async () => ({ volumes: [], downloads: 'C:/Downloads' }),
    listDirectory: async path => ({ path, entries: [] }),
  };
  for (const code of modules) {
    const exports = {};
    vm.runInNewContext(code, { document, exports, localStorage, innerWidth: 800, innerHeight: 450, navigator: { userAgent: 'Windows', clipboard }, require: () => api });
    Object.assign(api, exports);
  }
  const manager = new api.FileManager(notify, assert.fail);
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
  return { api, favorites, find, store, folder, Event };
}

test('breadcrumbs keep a whole drive or share root and escape directory names', () => {
  const { api } = setup();
  const paths = path => Array.from(api.pathSegments(path), segment => segment.path);
  assert.deepEqual(paths('D:\\Docs\\Work'), ['D:\\', 'D:\\Docs', 'D:\\Docs\\Work']);
  assert.deepEqual(paths('\\\\server\\share\\dir'), ['\\\\server\\share\\', '\\\\server\\share\\dir']);
  assert.deepEqual(paths('/data/work'), ['/', '/data', '/data/work']);
  assert.ok(!api.breadcrumbs('/<img src=x>').includes('<img'));
});

test('folder history restores the filter and drops forward history on a new visit', async () => {
  const { find, folder, Event } = setup();
  const view = await folder('D:\\Docs\\Work');
  const input = find('#files-filter');
  input.value = 'draft';
  input.dispatchEvent(new Event('input', { bubbles: true }));
  const click = async action => {
    find('[data-files="' + action + '"]').click();
    await new Promise(setImmediate);
  };
  await click('crumb');
  assert.equal(view.location, 'D:\\');
  assert.equal(input.value, '');
  await click('back');
  assert.equal(view.location, 'D:\\Docs\\Work');
  assert.equal(input.value, 'draft');
  await click('forward');
  assert.equal(view.location, 'D:\\');
  await click('back');
  view.openFavorite('C:\\Other');
  await new Promise(setImmediate);
  assert.equal(find('[data-files="forward"]').disabled, true);
});

test('selecting all then filtering never recycles a hidden item and cancel is safe', async () => {
  const { api, find, folder, Event } = setup();
  const removed = [];
  let accepted = false;
  api.listDirectory = async path => ({
    path, entries: ['draft.docx', 'final.pdf'].map(name => ({ path: path + '\\' + name, name, directory: false, size: 10, modified: null })),
  });
  api.confirm = async (message, options) => {
    assert.equal(options.focusCancel, true);
    assert.match(message, /draft\.docx/);
    assert.doesNotMatch(message, /final\.pdf/);
    return accepted;
  };
  api.recycleEntry = async path => removed.push(path);
  api.tasks = { run: async (_, __, work) => work(() => {}) };
  const view = await folder('D:\\Docs');
  view.operations.notify = () => {};
  const toggle = find('[data-files="toggle-selection"]');
  const list = find('.files-list');
  assert.equal(toggle.getAttribute('aria-pressed'), 'false');
  assert.equal(list.classList.contains('show-selection'), false);
  toggle.click();
  assert.equal(toggle.getAttribute('aria-pressed'), 'true');
  assert.equal(list.classList.contains('show-selection'), true);
  const all = find('[data-file-all]');
  all.checked = true;
  all.click();
  toggle.click();
  assert.equal(list.classList.contains('show-selection'), false);
  assert.equal(view.selection.items.length, 2);
  const input = find('#files-filter');
  input.value = 'draft';
  input.dispatchEvent(new Event('input', { bubbles: true }));
  assert.equal(view.selection.items.length, 1);
  const remove = find('[data-files="delete"]');
  remove.click();
  await new Promise(setImmediate);
  assert.deepEqual(removed, []);
  accepted = true;
  remove.click();
  await new Promise(setImmediate);
  assert.deepEqual(removed, ['D:\\Docs\\draft.docx']);
});

test('right-click delete targets the selection or just the newly clicked row', async () => {
  const { api, find, folder, Event } = setup();
  api.listDirectory = async path => ({
    path, entries: ['a.txt', 'b.zip', 'folder'].map(name => ({
      path: path + '\\' + name, name, directory: name === 'folder', size: 1, modified: null,
    })),
  });
  const view = await folder('D:\\Docs');
  const calls = [];
  view.operations.run = async (action, dir, entries) => calls.push([action, dir, ...entries.map(entry => entry.name)]);
  const menu = selector => {
    const target = find(selector);
    target.getBoundingClientRect = () => ({ left: 1, bottom: 1 });
    target.dispatchEvent(new Event('contextmenu', { bubbles: true, cancelable: true }));
    return find('.files-menu-quick [data-file-action="delete"]');
  };
  const first = menu('[data-file-index="0"]');
  assert.equal(first.textContent.trim(), '删除');
  first.click();
  const all = find('[data-file-all]');
  all.checked = true;
  all.click();
  menu('[data-file-index="1"]').click();
  view.selection.clear();
  view.selection.select(view.catalog.entries[0]);
  menu('[data-file-index="2"]').click();
  assert.equal(menu('.files-list'), null);
  assert.deepEqual(calls, [
    ['delete', 'D:\\Docs', 'a.txt'],
    ['delete', 'D:\\Docs', 'a.txt', 'b.zip', 'folder'],
    ['delete', 'D:\\Docs', 'folder'],
  ]);
});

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

test('copy address writes the opened folder even when an unsubmitted address is present', async () => {
  const events = [];
  const { find, folder } = setup(new Map(), value => events.push(value), { writeText: async path => events.push(path) });
  const path = 'D:\\project\\测量指导书';
  const view = await folder(path);
  find('#files-address').value = 'D:\\different';
  const button = find('[data-files="copy-address"]');
  assert.equal(button.hidden, false);
  assert.equal(button.getAttribute('aria-label'), '复制当前路径');
  button.click();
  await new Promise(setImmediate);
  assert.deepEqual(events, [path, '已复制路径']);
  assert.equal(view.location, path);
});

function conflict(relative, directory = false) {
  const incoming = { directory, size: 128, modified: 123456789, stamp: 'source' };
  return { relative, incoming, existing: { ...incoming, directory: false, size: 256, stamp: 'target' } };
}

test('paste choices span pages, keep unequal types safe and allow per-item overrides', async () => {
  const { api, find } = setup();
  const conflicts = Array.from({ length: 41 }, (_, i) => conflict('folder\\' + i, i === 0));
  const pending = api.choosePasteConflicts('E:\\<file>', true, [
    { conflicts, merges: 1 }, { conflicts: [conflict('<img>')], merges: 0 },
  ]);
  assert.ok(find('[data-choice="replace"][data-index="0"]').disabled);
  assert.equal(find('[data-choice="both"][data-index="1"]').getAttribute('aria-pressed'), 'true');
  find('[data-all="skip"]').click();
  find('[data-all="replace"]').click();
  assert.equal(find('[data-choice="skip"][data-index="0"]').getAttribute('aria-pressed'), 'true');
  find('[data-page="1"]').click();
  assert.equal(find('.paste-list img'), null);
  assert.equal(find('[data-choice="replace"][data-index="40"]').getAttribute('aria-pressed'), 'true');
  find('[data-choice="both"][data-index="40"]').click();
  find('[data-apply]').click();
  const result = await pending;
  assert.equal(result[0][0].choice, 'skip');
  assert.equal(result[0][39].choice, 'replace');
  assert.equal(result[0][40].choice, 'both');
  assert.equal(result[1][0].choice, 'replace');
  assert.equal(result[1][0].conflict.existing.stamp, 'target');
  assert.equal(find('.paste-dialog'), null);
});

test('cancel aborts the whole paste and cut retries retain skips and failures only', async () => {
  const { api, find } = setup();
  const events = [], refreshed = [], writes = [], previews = [];
  const ops = new api.FileOperations(msg => events.push(msg), () => {}, (dir, names) => refreshed.push([dir, names]));
  api.tasks = { run: (_, __, work) => work(() => {}) };
  api.previewPaste = async paths => {
    previews.push([...paths]);
    return paths.map(path => ({
      conflicts: path.endsWith('folder') ? [conflict('folder\\a.txt')] : [],
      merges: path.endsWith('folder') ? 1 : 0, error: path.endsWith('busy') ? 'locked' : null,
    }));
  };
  api.pasteEntry = async (path, dir, cut, decisions) => {
    writes.push(path);
    assert.ok(cut);
    const skip = decisions.some(d => d.choice === 'skip');
    return { name: path.slice(3), skipped: Number(skip), written: 1, replaced: 0, copies: 0 };
  };
  await ops.run('cut-entry', 'D:\\', ['first', 'folder', 'busy'].map(name => ({ name, path: 'D:\\' + name })));
  const cancel = ops.run('paste', 'E:\\');
  assert.equal(ops.canPaste, false);
  await ops.run('paste', 'E:\\');
  await new Promise(setImmediate);
  find('[data-cancel]').click();
  await cancel;
  assert.equal(ops.canPaste, true);
  assert.deepEqual([writes, refreshed], [[], []]);
  const paste = ops.run('paste', 'E:\\');
  await new Promise(setImmediate);
  find('[data-all="skip"]').click();
  find('[data-apply]').click();
  await paste;
  assert.deepEqual(writes, ['D:\\first', 'D:\\folder']);
  assert.deepEqual(refreshed.map(([dir]) => dir), ['D:\\', 'E:\\']);
  assert.match(events.at(-1), /文件操作失败/);
  const retry = ops.run('paste', 'E:\\');
  await new Promise(setImmediate);
  assert.equal(previews.length, 3);
  assert.deepEqual(previews.at(-1), ['D:\\folder', 'D:\\busy']);
  find('[data-cancel]').click();
  await retry;
});

test('folder paste uses the clicked directory, Ctrl+V respects text fields, Esc cancels a cut', async () => {
  const { api, find, folder, Event } = setup(new Map(), () => {});
  const destinations = [];
  const names = ['doc.txt', 'folder'];
  api.listDirectory = async path => ({ path, entries: names.map(name => ({
    path: path + '\\' + name, name, directory: name === 'folder', size: 1, modified: null,
  })) });
  api.tasks = { run: (_, __, work) => work(() => {}) };
  api.previewPaste = async () => [{ conflicts: [], merges: 0, error: null }];
  api.pasteEntry = async (_, dir) => {
    destinations.push(dir);
    const name = dir === 'D:\\Docs' ? 'doc - 副本.txt' : 'doc.txt';
    if (dir === 'D:\\Docs') names.push(name);
    return { name, written: 1, skipped: 0, copies: 1, replaced: 0 };
  };
  const key = (selector, key) => find(selector).dispatchEvent(Object.assign(new Event('keydown', { bubbles: true }), {
    key, ctrlKey: key === 'v',
  }));
  const view = await folder('D:\\Docs');
  const item = view.catalog.entries[0];
  await view.operations.run('cut-entry', view.location, [item]);
  assert.ok(find('.files-cut'));
  key('.files-list', 'Escape');
  assert.equal(find('.files-cut'), null);
  assert.equal(view.operations.canPaste, false);
  await view.operations.run('copy-entry', view.location, [item]);
  const target = find('[data-file-index="1"]');
  target.getBoundingClientRect = () => ({ left: 1, bottom: 1 });
  target.dispatchEvent(new Event('contextmenu', { bubbles: true, cancelable: true }));
  find('[data-file-action="paste"]').click();
  await new Promise(setImmediate);
  assert.deepEqual(destinations, ['D:\\Docs\\folder']);
  key('#files-filter', 'v');
  await new Promise(setImmediate);
  assert.equal(destinations.length, 1);
  key('[data-files="refresh"]', 'v');
  await new Promise(setImmediate);
  assert.deepEqual(destinations, ['D:\\Docs\\folder', 'D:\\Docs']);
  assert.equal(view.selection.items[0].name, 'doc - 副本.txt');
  assert.ok(view.operations.canPaste);
});

test('back restores the opened folder by path after reordering and scrolls only after restoring the old offset', async () => {
  const { api, find, folder, Event } = setup();
  const root = 'D:\\Docs';
  const names = ['Work 1', 'Work 2', 'Work 3'];
  api.listDirectory = async path => ({
    path, parent: root, entries: path === root ? names.map(name => ({
      name, path: root + '\\' + name, directory: true, size: null, modified: null,
    })) : [],
  });
  const view = await folder(root);
  const list = find('.files-list');
  const input = find('#files-filter');
  input.value = 'Work';
  input.dispatchEvent(new Event('input', { bubbles: true }));
  const seen = [];
  const proto = Object.getPrototypeOf(find('tr[data-file-index]'));
  const original = proto.scrollIntoView;
  proto.scrollIntoView = function(options) {
    seen.push([this.querySelector('.files-name-label').textContent, options.block, list.scrollTop]);
    list.scrollTop = 470;
  };
  try {
    list.scrollTop = 260; // navigation may start before the browser dispatches scroll
    find('tr[data-file-index="2"]').dispatchEvent(new Event('dblclick', { bubbles: true }));
    await new Promise(setImmediate);
    assert.equal(view.location, root + '\\Work 3');
    names.unshift('Work 0');
    find('[data-files="back"]').click();
    await new Promise(setImmediate);
    assert.equal(input.value, 'Work');
    assert.equal(find('.files-selected .files-name-label').textContent, 'Work 3');
    assert.equal(view.selection.items.length, 1);
    assert.deepEqual(seen, [['Work 3', 'nearest', 260]]);
    assert.equal(view.scrollTop, 470);
    find('[data-files="forward"]').click();
    await new Promise(setImmediate);
    assert.equal(view.selection.items.length, 0);
    names.pop();
    find('[data-files="back"]').click();
    await new Promise(setImmediate);
    assert.equal(view.selection.items.length, 0);
    assert.equal(seen.length, 1);
  } finally {
    if (original) proto.scrollIntoView = original;
    else delete proto.scrollIntoView;
  }
});

test('up and ancestor breadcrumbs reveal the direct child and never select a same-named file', async () => {
  const { api, find, folder } = setup();
  const root = 'D:\\';
  const docs = root + 'Docs';
  const work = docs + '\\Work';
  let isFolder = true;
  api.listDirectory = async path => ({
    path, parent: path === work ? docs : root,
    entries: path === work ? [] : [{
      name: path === docs ? 'Work' : 'Docs', path: path === docs ? work : docs,
      directory: isFolder, size: null, modified: null,
    }],
  });
  const view = await folder(work);
  const proto = Object.getPrototypeOf(find('.files-list').ownerDocument.createElement('tr'));
  const original = proto.scrollIntoView;
  proto.scrollIntoView = () => {};
  const click = async action => {
    find('[data-files="' + action + '"]').click();
    await new Promise(setImmediate);
  };
  try {
    await click('up');
    assert.equal(view.selection.items[0].path, work);
    await click('back');
    await click('crumb');
    assert.equal(view.location, root);
    assert.equal(view.selection.items[0].path, docs);
    await click('back');
    isFolder = false;
    await click('up');
    assert.equal(view.selection.items.length, 0);
  } finally {
    if (original) proto.scrollIntoView = original;
    else delete proto.scrollIntoView;
  }
});
