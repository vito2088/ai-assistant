import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import vm from 'node:vm';
import { parseHTML } from 'linkedom';
import ts from 'typescript';

const scripts = {};
for (const name of ['shared/workspace-tabs', 'features/browser/address', 'features/browser/history', 'features/browser/browser-view', 'features/browser/browser']) {
  const source = await readFile(new URL(`../src/${name}.ts`, import.meta.url), 'utf8');
  scripts[name] = ts.transpileModule(source, {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  }).outputText;
}

function setup(store = new Map()) {
  const localStorage = {
    getItem: key => store.get(key) ?? null,
    setItem: (key, value) => store.set(key, value),
    removeItem: key => store.delete(key),
  };
  const { document, Event } = parseHTML('<html><body><main></main></body></html>');
  const create = document.createElement.bind(document);
  document.createElement = name => {
    const node = create(name);
    if (name === 'dialog') {
      node.showModal = () => node.setAttribute('open', '');
      node.close = () => node.removeAttribute('open');
    }
    return node;
  };
  document.defaultView.HTMLElement.prototype.scrollIntoView = () => {};
  const errors = [], navigations = [];
  let receive;
  const api = {
    h: s => s, t: s => s, escapeHtml: s => s, getLocale: () => 'zh-CN', svgIcon: () => '<svg/>',
    BrowserBookmarks: class { mount() {} close() {} },
    BrowserSurface: class { show() {} },
    listen: async (_, handler) => { receive = handler; },
    navigate: async (_, url) => { navigations.push(url); }, closeTab: async () => {},
    confirm: async () => true,
    browserAction: async () => {},
  };
  for (const code of Object.values(scripts)) {
    const exports = {};
    vm.runInNewContext(code, { document, localStorage, window: { setInterval: () => 1 }, URL, exports, require: () => api });
    Object.assign(api, exports);
  }
  const workspace = new api.BrowserWorkspace(error => errors.push(error));
  workspace.mount(document.querySelector('main'));
  const find = selector => document.querySelector(selector);
  const dispatch = (selector, type) => find(selector).dispatchEvent(new Event(type, { bubbles: true, cancelable: true }));
  const submit = async (input = 'https://example.org/') => {
    find('#browser-address').value = input;
    dispatch('.browser-toolbar', 'submit');
    await new Promise(setImmediate);
  };
  const loading = (id, loading) => receive({ payload: { id, loading, url: 'https://example.org/', title: null, popup: false } });
  const key = key => find('#browser-address').dispatchEvent(Object.assign(new Event('keydown', { bubbles: true, cancelable: true }), { key }));
  const update = payload => receive({ payload: { id: 1, loading: null, url: null, title: null, popup: false, ...payload } });
  return { api, errors, find, submit, loading, bar: find('.browser-progress'), key, update, dispatch, navigations, store };
}

test('floating address suggestions leave native page bounds unchanged and release the clip on dismissal', async () => {
  const source = await readFile(new URL('../src/features/browser/browser-surface.ts', import.meta.url), 'utf8');
  const { outputText } = ts.transpileModule(source, {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  });
  const { find, submit } = setup();
  await submit('example.org');
  const viewport = find('.browser-viewport');
  const address = find('#browser-address');
  const menu = find('#browser-suggestions');
  assert.equal(address.parentElement, menu.parentElement);
  viewport.getBoundingClientRect = () => ({ x: 200, y: 100, right: 1000, bottom: 700, width: 800, height: 600 });
  menu.getBoundingClientRect = () => ({ left: 326, top: 95, bottom: 153, width: 510, height: 58 });
  const calls = [], exports = {};
  const document = viewport.ownerDocument;
  Object.defineProperty(document, 'visibilityState', { value: 'visible' });
  vm.runInNewContext(outputText, {
    document, exports, window: document.defaultView, requestAnimationFrame: setImmediate,
    MutationObserver: class { observe() {} },
    ResizeObserver: class { observe() {} disconnect() {} },
    require: () => ({ present: async (id, bounds) => calls.push(structuredClone({ id, bounds })) }),
  });
  const surface = new exports.BrowserSurface(assert.fail);
  const sync = async () => {
    surface.show(viewport, 1);
    await new Promise(setImmediate);
    return calls.at(-1);
  };
  const page = await sync();
  assert.equal(page.id, 1);
  address.click();
  assert.deepEqual(await sync(), { id: 1, bounds: {
    ...page.bounds, overlay: { x: 126, y: -5, width: 510, height: 58 },
  } });
  address.blur();
  assert.deepEqual(await sync(), page);
});

test('recent sites survive a restart and address matches can be selected with the keyboard', async () => {
  const first = setup();
  assert.equal(first.bar.parentElement, first.find('.browser-toolbar'));
  assert.equal(first.find('.browser-recent').hidden, true);
  await first.submit('example.org');
  first.loading(1, true);
  first.update({ title: 'Example title' });
  first.loading(1, false);
  first.update({ loading: false, url: 'https://example.org/more' });
  await first.submit('another.test');
  const { find, key, dispatch, navigations } = setup(first.store);
  assert.equal(find('.browser-recent').querySelectorAll('[data-visit]').length, 2);
  assert.equal(find('.browser-recent [data-visit]').dataset.visit, 'https://another.test/');
  const input = find('#browser-address');
  input.click();
  assert.equal(find('#browser-suggestions').children.length, 3);
  key('Escape');
  assert.equal(find('#browser-suggestions').hidden, true);
  input.value = 'EXAMPLE.ORG';
  dispatch('#browser-address', 'input');
  assert.equal(find('#browser-suggestions').children.length, 2);
  key('ArrowDown');
  key('ArrowDown');
  key('Enter');
  await new Promise(setImmediate);
  assert.deepEqual(navigations, ['https://example.org/']);
  assert.equal(input.getAttribute('aria-expanded'), 'false');
});

test('history filters, deletes one URL and clears all recommendations only after confirmation', async () => {
  const { find, submit, loading, dispatch, api, store, update } = setup();
  await submit();
  loading(1, false);
  loading(1, false);
  update({ title: 'Documents' });
  await submit('another.test');
  find('[data-tab-action="add"]').click();
  find('[data-history-open]').click();
  assert.equal(find('.browser-history ul').children.length, 2);
  find('.browser-history input').value = 'docu';
  dispatch('.browser-history input', 'input');
  assert.equal(find('.browser-history ul').children.length, 1);
  find('[data-remove-visit]').click();
  assert.equal(find('.browser-recent').querySelectorAll('[data-visit]').length, 1);
  api.confirm = async () => false;
  find('[data-history-clear]').click();
  await new Promise(setImmediate);
  assert.equal(store.size, 1);
  api.confirm = async () => true;
  find('[data-history-clear]').click();
  await new Promise(setImmediate);
  assert.equal(find('.browser-history ul').textContent, '暂无历史记录');
  assert.equal(find('.browser-recent').hidden, true);
  find('[data-history-close]').click();
  update({ title: 'Late title' });
  find('#browser-address').click();
  assert.equal(find('#browser-suggestions').hidden, true);
  assert.equal(store.size, 0);
});

test('rejected navigation and credential URLs do not enter history', async () => {
  const { api, submit, store } = setup();
  await submit('https://name:password@example.org/');
  api.navigate = async () => { throw Error('rejected'); };
  await submit('invalid.test');
  assert.equal(store.size, 0);
});

test('default context menu is cancelled without swallowing feature-specific handlers', async () => {
  const { window, document, Event } = parseHTML('<html><body><input><main></main></body></html>');
  const source = await readFile(new URL('../src/shared/context-menu.ts', import.meta.url), 'utf8');
  vm.runInNewContext(source, { window });
  let opened = false;
  document.querySelector('main').addEventListener('contextmenu', () => { opened = true; });
  for (const tag of ['main', 'input']) {
    const event = new Event('contextmenu', { bubbles: true, cancelable: true });
    document.querySelector(tag).dispatchEvent(event);
    assert.equal(event.defaultPrevented, true);
  }
  assert.equal(opened, true);
});

test('page menu routes only trusted choices and provides contextual link actions', async () => {
  const { window, document, Event, HTMLInputElement, HTMLTextAreaElement } =
    parseHTML('<html><body><a href="https://example.org/">example</a></body></html>');
  const source = await readFile(new URL('../src-tauri/src/browser/page-menu.js', import.meta.url), 'utf8');
  const requests = [];
  window.open = url => requests.push(url);
  window.getSelection = () => null;
  const link = document.querySelector('a');
  Object.defineProperty(link, 'protocol', { value: 'https:' });
  let shadow;
  const create = document.createElement.bind(document);
  document.createElement = tag => {
    const el = create(tag);
    if (tag === 'div') el.attachShadow = () => (shadow = document.createDocumentFragment());
    return el;
  };
  vm.runInNewContext(source + "('about:blank#test/', 'zh-CN')", {
    window, document, HTMLInputElement, HTMLTextAreaElement, innerWidth: 600, innerHeight: 400,
    CSSStyleSheet: class { replaceSync() {} },
  });
  const send = (node, type, isTrusted = true) => {
    const event = new Event(type, { bubbles: true, cancelable: true });
    Object.defineProperty(event, 'isTrusted', { value: isTrusted });
    node.dispatchEvent(event);
    return event;
  };
  assert.equal(send(link, 'contextmenu', false).defaultPrevented, true);
  assert.equal(shadow, undefined);
  for (const [caption, name] of [['刷新', 'reload'], ['检查', 'inspect']]) {
    send(link, 'contextmenu');
    const buttons = [...shadow.querySelectorAll('button')];
    assert.deepEqual(buttons.map(b => b.textContent), ['后退', '前进', '刷新', '在新标签页打开', '复制链接', '检查']);
    const button = buttons.find(b => b.textContent === caption);
    send(button, 'click', false);
    assert.equal(requests.length, 0);
    send(button, 'click');
    assert.equal(requests.pop(), 'about:blank#test/' + name);
  }
});

test('switching and closing tabs keeps the active progress bar in sync', async () => {
  const { find, submit, loading, bar } = setup();
  await submit();
  loading(1, true);
  find('[data-tab-action="add"]').click();
  assert.equal(bar.getAttribute('aria-hidden'), 'true');
  find('[data-tab-action="select"][data-tab-id="1"]').click();
  assert.equal(bar.dataset.phase, 'loading');
  find('[data-tab-action="close"][data-tab-id="1"]').click();
  loading(1, false);
  assert.equal(bar.getAttribute('aria-hidden'), 'true');
});

test('progress follows active navigation, completes without shifting the page and clears on failure', async () => {
  const { bar, api, errors, find, submit, loading } = setup();
  await submit();
  assert.equal(bar.dataset.phase, 'loading');
  assert.equal(find('.browser-status').hidden, true);
  loading(1, false);
  assert.equal(bar.dataset.phase, 'done');
  find('[data-browser="reload"]').click();
  assert.equal(bar.dataset.phase, 'loading');
  loading(1, false);
  api.browserAction = async () => { throw Error('reload failed'); };
  find('[data-browser="reload"]').click();
  await new Promise(setImmediate);
  assert.equal(errors.length, 1);
  assert.equal(bar.getAttribute('aria-hidden'), 'true');
  api.navigate = async () => { throw Error('navigation failed'); };
  await submit();
  assert.equal(find('.browser-status').hidden, false);
  assert.equal(bar.getAttribute('aria-hidden'), 'true');
  assert.equal(bar.dataset.phase, undefined);
});
