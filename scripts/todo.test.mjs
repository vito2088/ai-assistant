import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import vm from 'node:vm';
import { parseHTML } from 'linkedom';
import ts from 'typescript';
import MarkdownIt from 'markdown-it';

const compile = source => ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
}).outputText;
const markdown = {};
const markdownSource = compile(await readFile(new URL('../src/features/documents/markdown.ts', import.meta.url), 'utf8'));
vm.runInNewContext(markdownSource, { exports: markdown, require: () => ({ default: MarkdownIt }) });
test('Markdown summaries and detailed views preserve text and block active HTML and remote images', () => {
  assert.equal(markdown.markdownSummary('## **Hello**'), 'Hello');
  const html = markdown.markdown('## **Hello**\n\n- one\n- two\n\n<script>bad()</script> ![image](https://example.com/x) [unsafe](javascript:alert(1))');
  assert.match(html, /<h2><strong>Hello<\/strong><\/h2>/);
  assert.match(html, /<li>two<\/li>/);
  assert.doesNotMatch(html, /<script|<img|href="javascript/);
});

const timeline = {};
vm.runInNewContext(compile(await readFile(new URL('../src/features/documents/todo-timeline.ts', import.meta.url), 'utf8')), { exports: timeline });

test('timeline groups by local day, Monday-start week and calendar month', () => {
  const task = (id, year, month, day, hour) => ({ id, createdAt: new Date(year, month - 1, day, hour).getTime() });
  const tasks = [task('sunday', 2026, 12, 6, 23), task('monday', 2026, 12, 7, 0),
    task('year-end', 2026, 12, 31, 20), task('new-year', 2027, 1, 1, 1), task('monday-late', 2026, 12, 7, 20),
    { id: 'unknown', createdAt: NaN }];
  const grouped = period => Array.from(timeline.groupTodos(tasks, period, 'en'), group => group.items.map(item => item.id).join(','));
  assert.deepEqual(grouped('day'), ['new-year', 'year-end', 'monday,monday-late', 'sunday', 'unknown']);
  assert.deepEqual(grouped('week'), ['year-end,new-year', 'monday,monday-late', 'sunday', 'unknown']);
  assert.deepEqual(grouped('month'), ['new-year', 'sunday,monday,year-end,monday-late', 'unknown']);
  assert.equal(timeline.parseTodoGrouping(null), 'none');
  const rescheduled = { ...tasks[0], scheduledAt: tasks[1].createdAt };
  assert.equal(timeline.groupTodos([rescheduled], 'day', 'en')[0].id, String(tasks[1].createdAt));
});

test('tag filtering composes with the timeline and surfaces a matching child independently', async () => {
  const api = {
    ...timeline, ...markdown, svgIcon: () => '', todoImageStrip: () => '', getLocale: () => 'en',
    h: text => text, t: text => text,
    escapeHtml: text => text.replaceAll('<', '&lt;').replaceAll('>', '&gt;'),
  };
  for (const name of ['todo-tags', 'todo-view']) {
    const exports = {};
    const source = await readFile(new URL(`../src/features/documents/${name}.ts`, import.meta.url), 'utf8');
    vm.runInNewContext(compile(source), { exports, require: () => api });
    Object.assign(api, exports);
  }
  const tasks = [
    { id: 1, text: 'Parent', createdAt: 42, completed: false },
    { id: 2, text: 'Matching child', createdAt: 45, parentId: 1, completed: false, tagIds: [5, 6] },
    { id: 3, text: 'Other task', createdAt: 46, completed: false, tagIds: [6] },
  ];
  const composer = {
    todoDraft: 'Draft', todoError: '', todoImages: [], savingTodo: false, pastingTodoImages: false,
    todoTags: [{ id: 5, name: '<Work>', color: '#204ee4' }, { id: 6, name: 'Urgent', color: 'orange' }], draftTagIds: [5, 6],
  };
  const render = filter => parseHTML(api.todoPage(tasks, composer, 'none', 'day', false, filter)).document;
  const filtered = render(5);
  assert.ok(filtered.querySelector('.todo-timeline'));
  assert.ok(filtered.querySelector('.todo-tag-picker[open]'));
  assert.ok(filtered.querySelector('[data-action="todo-details"][data-id="2"]'));
  for (const action of ['compact', 'create-todo-tag', 'manage-todo-tags']) {
    const button = filtered.querySelector(`[data-action="${action}"]`);
    assert.equal(button.getAttribute('aria-label'), button.textContent);
    assert.equal(button.title, button.textContent);
  }
  for (const main of [true, false]) {
    const { document } = parseHTML(api.todoForm(composer, main));
    assert.equal(document.querySelectorAll('#todo-form button[type="submit"]').length, 1);
    assert.equal(!!document.querySelector('[data-action="create-todo-tag"]'), main);
  }
  assert.equal(filtered.querySelector('[data-todo-drop="1"]'), null);
  assert.equal(filtered.querySelector('[data-todo-drop="3"]'), null);
  const tag = filtered.querySelector('[data-todo-drop="2"] .todo-tag');
  assert.equal(tag.textContent, '<Work>');
  assert.equal(tag.dataset.tagColor, 'custom');
  assert.equal(tag.style.getPropertyValue('--tag-bg'), '#204ee4');
  assert.equal(tag.style.getPropertyValue('--tag-ink'), '#fff');
  assert.equal(filtered.querySelector('#todo-form .todo-tag').style.getPropertyValue('--tag-bg'), '#204ee4');
  assert.equal(filtered.querySelector('[data-todo-drag]').dataset.todoDrag, '2');
  assert.ok(filtered.querySelector('[data-action="promote-todo"]'));
  const leaf = { id: 4, parentId: 2, text: 'Leaf', createdAt: 47, completed: false, tagIds: [7] };
  const tree = [...tasks, leaf];
  const filteredLeaf = parseHTML(api.todoPage(tree, composer, 'none', 'none', false, 7)).document;
  assert.equal(filteredLeaf.querySelector('[data-action="add-subtodo"]'), null);
  const compact = parseHTML(api.compactTodoRows(tree, () => '', [], tree)).document;
  assert.ok(compact.querySelector('[data-todo-drop="1"] [data-action="add-subtodo"]'));
  assert.ok(compact.querySelector('[data-todo-drop="2"] [data-action="add-subtodo"]'));
  assert.equal(compact.querySelector('[data-todo-drop="4"] [data-action="add-subtodo"]'), null);
  assert.equal(compact.querySelectorAll('.todo-children .todo-children .compact-row').length, 1);
  assert.equal(filtered.querySelectorAll('#todo-form input[checked]').length, 2);
  assert.equal(render('all').querySelectorAll('.todo-row').length, 3);
  assert.equal(render('untagged').querySelector('.todo-row .todo-text').textContent, 'Parent');
  assert.match(render(99).querySelector('.empty').textContent, /没有符合标签筛选的事项/);

  // The progress ring uses the filtered rows, including matching descendants.
  tasks[1].completed = true;
  const progress = filter => render(filter).querySelector('.todo-count i').style.getPropertyValue('--progress');
  assert.equal(progress('all'), '33%');
  assert.equal(progress(5), '100%');
  assert.equal(progress(6), '50%');
  assert.equal(progress(99), '0%');
});

test('pointer drag nests, promotes one level, returns to root and cancels safely', async () => {
  const { document, window, Event } = parseHTML(`<main><div data-todo-drop="root"></div><div class="scroll-area">
    <div data-todo-drop="3"><button data-todo-drag="3"></button></div><div data-todo-drop="4"></div></div></main>`);
  const exports = {};
  vm.runInNewContext(compile(await readFile(new URL('../src/features/documents/todo-drag.ts', import.meta.url), 'utf8')), { exports, document, window });
  const app = document.querySelector('main');
  const handle = app.querySelector('button');
  const source = handle.parentElement;
  const target = app.querySelector('[data-todo-drop="4"]');
  const root = app.querySelector('[data-todo-drop="root"]');
  let captured = false;
  app.setPointerCapture = () => { captured = true; };
  app.hasPointerCapture = () => captured;
  app.releasePointerCapture = () => { captured = false; };
  source.getBoundingClientRect = () => ({ left: 60, top: 110, bottom: 150 });
  app.querySelector('.scroll-area').getBoundingClientRect = () => ({ top: 60, bottom: 600, left: 0, right: 400 });
  document.elementFromPoint = (x, y) => y < 60 ? root : y > 150 ? target : source;
  const calls = [];
  const items = [{ id: 1 }, { id: 2, parentId: 1 }, { id: 3, parentId: 2 }, { id: 4 }];
  exports.installTodoDrag(app, () => items, (id, parent) => calls.push([id, parent]));
  const send = (type, x, y) => handle.dispatchEvent(Object.assign(new Event(type, { bubbles: true }), {
    clientX: x, clientY: y, pointerId: 5, button: 0, isPrimary: true,
  }));
  for (const [x, y, expected] of [[80, 180, target], [42, 120, source], [80, 32, root]]) {
    send('pointerdown', 80, 120);
    send('pointermove', x, y);
    assert.equal(app.querySelector('.todo-drop-active'), expected);
    send('pointerup', x, y);
    assert.equal(captured, false);
    assert.equal(app.querySelector('.todo-drop-active'), null);
  }
  send('pointerdown', 80, 120);
  send('pointermove', 80, 180);
  send('pointercancel', 80, 180);
  send('pointerup', 80, 180);
  assert.deepEqual(calls, [[3, 4], [3, 1], [3, null]]);
});

test('tag management creates custom colors, renames tags and confirms deletion', async () => {
  const source = await readFile(new URL('../src/features/documents/todo-tags.ts', import.meta.url), 'utf8');
  const { document, Event } = parseHTML('<main></main>');
  const app = document.querySelector('main');
  const createElement = document.createElement.bind(document);
  document.createElement = name => {
    const element = createElement(name);
    if (name === 'dialog') {
      element.showModal = () => element.setAttribute('open', '');
      element.close = () => element.removeAttribute('open');
    }
    return element;
  };
  const exports = {}, sent = [], saved = [], deleted = [];
  const tag = { id: 7, name: 'Work', color: 'green' };
  let confirmed = false;
  const api = {
    h: text => text, t: text => text, escapeHtml: text => text,
    confirm: async () => confirmed,
    invoke: async (name, args) => {
      sent.push([name, { ...args }]);
      return { ...tag, name: args.name, color: args.color };
    },
  };
  vm.runInNewContext(compile(source), { document, exports, require: () => api });
  const open = tags => {
    const management = tags ? { tags, onDeleted: id => deleted.push(id) } : undefined;
    exports.openTodoTagEditor(app, value => saved.push(value), () => {}, management);
    return app.querySelector('form');
  };
  const chooseColor = (form, color) => {
    const radio = form.querySelector(`input[type="radio"][value="${color}"]`);
    radio.checked = true;
    radio.dispatchEvent(new Event('change'));
  };
  const submit = async form => {
    form.dispatchEvent(new Event('submit', { cancelable: true }));
    await new Promise(resolve => setImmediate(resolve));
  };
  let form = open();
  assert.equal(form.querySelector('input[checked]').value, 'purple');
  form.querySelector('#todo-tag-name').value = 'Work';
  const picker = form.querySelector('input[type="color"]');
  picker.value = '#e1b022';
  picker.dispatchEvent(new Event('input'));
  await submit(form);
  assert.deepEqual(sent[0], ['create_todo_tag', { name: 'Work', color: '#e1b022' }]);

  form = open(saved);
  assert.equal(form.querySelector('input[type="color"]').value, '#e1b022');
  assert.equal(form.querySelector('[data-edit-tag]').getAttribute('aria-pressed'), 'true');
  form.querySelector('#todo-tag-name').value = 'Orders';
  chooseColor(form, 'blue');
  await submit(form);
  assert.deepEqual(sent[1], ['update_todo_tag', { id: 7, name: 'Orders', color: 'blue' }]);
  assert.equal(saved[1].color, 'blue');

  form = open([saved[1]]);
  assert.equal(form.querySelector('[data-edit-tag]').getAttribute('aria-pressed'), 'true');
  const remove = form.querySelector('[data-delete-tag]');
  remove.click();
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(sent.length, 2);
  assert.ok(app.contains(form));
  confirmed = true;
  remove.click();
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(sent[2], ['delete_todo_tag', { id: 7 }]);
  assert.deepEqual(deleted, [7]);
  assert.equal(app.querySelector('dialog'), null);
});

test('the edit dialog saves the task text and tags only on submit', async () => {
  const editor = await readFile(new URL('../src/features/documents/todo-editor.ts', import.meta.url), 'utf8');
  const tagsSource = await readFile(new URL('../src/features/documents/todo-tags.ts', import.meta.url), 'utf8');
  const { document, Event } = parseHTML('<main></main>');
  const app = document.querySelector('main');
  const createElement = document.createElement.bind(document);
  document.createElement = name => {
    const element = createElement(name);
    if (name === 'dialog') {
      element.showModal = () => element.setAttribute('open', '');
      element.close = () => element.removeAttribute('open');
    }
    return element;
  };
  const todo = { id: 7, text: 'Original', completed: true, createdAt: 42, tagIds: [1] };
  const tags = [{ id: 1, name: 'Work' }, { id: 2, name: 'Personal' }];
  const calls = [];
  let succeed;
  const exports = {}, tagApi = {}, saved = [];
  function invoke(name, args) { calls.push([name, args.id, args.parentId, args.text, Array.from(args.tagIds)]); return new Promise(resolve => { succeed = resolve; }); }
  const i18n = { h: text => text, t: text => text, escapeHtml: text => text };
  vm.runInNewContext(compile(tagsSource), { exports: tagApi, require: () => ({ ...i18n, svgIcon: () => '' }) });
  vm.runInNewContext(compile(editor), { document, exports, require: () => ({
    ...i18n, ...tagApi,
    invoke, svgIcon: () => '',
    todoImageStrip: () => '', loadTodoThumbnails: () => {}, releaseTodoImages: () => {},
    attachMarkdown: () => () => {}, todoImagePayload: images => images,
  }) });
  const open = () => { exports.openTodoEditor(app, todo, item => saved.push([item.id, item.text]), tags); return app.querySelector('dialog[open]'); };
  let dialog = open();
  dialog.querySelector('textarea').value = 'Cancelled draft';
  dialog.querySelector('[data-close-editor]').click();
  assert.equal(app.querySelector('dialog'), null);
  assert.equal(calls.length, 0);

  dialog = open();
  assert.equal(dialog.querySelector('textarea').value, 'Original');
  assert.equal(dialog.querySelector('input[checked]').value, '1');
  dialog.querySelector('textarea').value = 'Updated';
  dialog.querySelector('input[value="1"]').checked = false;
  dialog.querySelector('input[value="2"]').checked = true;
  const submit = () => dialog.querySelector('form').dispatchEvent(new Event('submit', { cancelable: true }));
  submit();
  submit();
  assert.deepEqual(calls, [['save_todo_with_images', 7, null, 'Updated', [2]]]);
  assert.equal(saved.length, 0);
  succeed({ ...todo, text: 'Updated', imageIds: [] });
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(app.querySelector('dialog'), null);
  assert.deepEqual(saved, [[7, 'Updated']]);

  exports.openTodoEditor(app, { ...todo, imageIds: [99] }, item => saved.push([item.id, item.text]), tags, 'child');
  dialog = app.querySelector('dialog[open]');
  assert.equal(dialog.querySelector('textarea').value, '');
  assert.equal(dialog.querySelector('#todo-edit-time').value, '');
  assert.equal(dialog.querySelector('button[type="submit"]').textContent, '添加子事项');
  dialog.querySelector('textarea').value = 'Child';
  dialog.querySelector('input[name="todo-tag"]').checked = true;
  dialog.querySelector('form').dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
  assert.deepEqual(calls[1], ['save_todo_with_images', null, 7, 'Child', [1]]);
  succeed({ id: 8, text: 'Child', parentId: 7, completed: false, createdAt: 43 });
  await new Promise(setImmediate);
  assert.deepEqual(saved[1], [8, 'Child']);
});

test('image paste shows a temporary preview and can save an image-only edit', async () => {
  const imagesSource = await readFile(new URL('../src/features/documents/todo-images.ts', import.meta.url), 'utf8');
  const editorSource = await readFile(new URL('../src/features/documents/todo-editor.ts', import.meta.url), 'utf8');
  const { document, Event } = parseHTML('<main></main>');
  const app = document.querySelector('main');
  const createElement = document.createElement.bind(document);
  const png = 'data:image/png;base64,AAAB';
  document.createElement = name => {
    const element = createElement(name);
    if (name === 'dialog') {
      element.showModal = () => element.setAttribute('open', '');
      element.close = () => element.removeAttribute('open');
    } else if (name === 'canvas') {
      element.getContext = () => ({ drawImage() {} });
      element.toBlob = resolve => resolve(new Blob(['png'], { type: 'image/png' }));
    }
    return element;
  };
  const revoked = [], copied = [];
  Object.assign(document.defaultView.HTMLImageElement.prototype, {
    decode: async () => {},
  });
  const api = {
    invoke: async (name, arguments_) => {
      calls.push({ name, arguments_ });
      return { id: 7, text: '', completed: false, createdAt: 42, imageIds: [10] };
    },
    h: (text, values = []) => text.replace(/\{(\d+)\}/g, (_, index) => values[index]),
    t: text => text,
    escapeHtml: text => text,
    svgIcon: () => '',
  };
  const calls = [], images = {}, editor = {}, saved = [];
  vm.runInNewContext(compile(imagesSource), {
    document, exports: images, require: () => api, atob, Blob,
    ClipboardItem: class { constructor(data) { this.data = data; } },
    navigator: { clipboard: { write: async ([item]) => copied.push(item.data['image/png']) } },
    createImageBitmap: async () => ({ width: 200, height: 100, close() {} }),
    FileReader: class {
      readAsDataURL() { this.result = png; this.onload(); }
    },
    URL: { createObjectURL: () => 'blob:preview', revokeObjectURL: url => revoked.push(url) },
  });
  vm.runInNewContext(compile(editorSource), { document, exports: editor, require: () => ({ ...api, ...images, attachMarkdown: () => () => {} }) });
  editor.openTodoEditor(app, { id: 7, text: '', completed: false, createdAt: 42 }, item => saved.push(item));
  const form = app.querySelector('form');
  const paste = files => {
    const event = new Event('paste', { cancelable: true });
    Object.defineProperty(event, 'clipboardData', { value: { items: [], files } });
    form.dispatchEvent(event);
    return event;
  };
  assert.equal(paste([]).defaultPrevented, false);
  assert.equal(paste([{ type: 'image/png', size: 3 }]).defaultPrevented, true);
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(form.querySelector('img').getAttribute('src'), 'blob:preview');
  form.querySelector('[data-preview-image]').click();
  await new Promise(setImmediate);
  const viewer = app.querySelector('.todo-images-dialog');
  assert.equal(viewer.querySelector('img').getAttribute('src'), png);
  assert.equal(viewer.querySelector('[data-copy]').disabled, false);
  viewer.querySelector('[data-copy]').click();
  await new Promise(setImmediate);
  assert.equal(copied[0].type, 'image/png');
  assert.equal(Buffer.from(await copied[0].arrayBuffer()).toString('base64'), 'AAAB');
  viewer.querySelector('[data-close-images]').click();
  assert.equal(form.querySelector('img').getAttribute('src'), 'blob:preview');
  assert.equal(calls.length, 0);
  form.dispatchEvent(new Event('submit', { cancelable: true }));
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(calls[0].name, 'save_todo_with_images');
  assert.equal(calls[0].arguments_.text, '');
  assert.deepEqual(JSON.parse(JSON.stringify(calls[0].arguments_.images)), [{ kind: 'pasted', dataUrl: png }]);
  assert.deepEqual(saved[0].imageIds, [10]);
  assert.deepEqual(revoked, ['blob:preview']);
});

test('AI suggestions stay separate and saving a rescheduled multiline draft passes its date and time', async () => {
  const { document, Event } = parseHTML('<main></main>');
  const app = document.querySelector('main');
  const createElement = document.createElement.bind(document);
  document.createElement = name => {
    const element = createElement(name);
    if (name === 'dialog') {
      element.showModal = () => element.setAttribute('open', '');
      element.close = () => element.removeAttribute('open');
    }
    return element;
  };
  const todo = { id: 5, text: 'Original\nSecond line', completed: false, createdAt: 42 };
  const aiCalls = [], saves = [], exports = {};
  const editor = await readFile(new URL('../src/features/documents/todo-editor.ts', import.meta.url), 'utf8');
  vm.runInNewContext(compile(editor), { document, exports, AbortController, require: () => ({
    h: text => text, t: text => text, svgIcon: () => '',
    todoImageStrip: () => '', loadTodoThumbnails: () => {}, releaseTodoImages: () => {},
    attachMarkdown: () => () => {}, todoImagePayload: images => images,
    requestMainAi: async (_prompt, text) => { aiCalls.push(JSON.parse(text)); return 'Suggestion\nAction item'; },
    invoke: async (_name, args) => { saves.push(args); return { ...todo, text: args.text, scheduledAt: args.time.scheduledAt }; },
  }) });
  exports.openTodoEditor(app, todo, () => {});
  const form = app.querySelector('form');
  const input = form.querySelector('#todo-edit-text');
  const settle = () => new Promise(resolve => setImmediate(resolve));
  form.querySelector('[data-ai-instruction]').value = 'Shorten';
  form.querySelector('[data-ai-polish]').click();
  await settle();
  assert.deepEqual(aiCalls, [{ task: todo.text, editingRequest: 'Shorten' }]);
  assert.equal(input.value, todo.text);
  assert.equal(saves.length, 0);
  form.querySelector('[data-ai-dismiss]').click();
  assert.equal(form.querySelector('[data-ai-preview]').hidden, true);
  assert.equal(input.value, todo.text);
  form.querySelector('[data-ai-polish]').click();
  await settle();
  form.querySelector('[data-ai-apply]').click();
  assert.equal(input.value, 'Suggestion\nAction item');
  assert.equal(saves.length, 0);
  form.querySelector('#todo-edit-time').value = '2026-12-19T09:30';
  form.dispatchEvent(new Event('submit', { cancelable: true }));
  await settle();
  assert.equal(saves[0].text, 'Suggestion\nAction item');
  assert.equal(saves[0].time.scheduledAt, new Date('2026-12-19T09:30').getTime());
});

test('Markdown editing wraps the selection, toggles preview, continues lists and respects IME', () => {
  const { document, Event } = parseHTML('<form><textarea></textarea></form>');
  const exports = {};
  vm.runInNewContext(markdownSource, {
    exports, document, Event, require: () => ({ default: MarkdownIt, t: text => text, h: text => text }),
  });
  const input = document.querySelector('textarea');
  input.maxLength = 200;
  input.setSelectionRange = (a, b) => { input.selectionStart = a; input.selectionEnd = b; };
  input.setRangeText = (text, a, b) => { input.value = input.value.slice(0, a) + text + input.value.slice(b); };
  input.value = 'one';
  input.setSelectionRange(0, 3);
  exports.attachMarkdown(input);
  const key = (key, props = {}) => input.dispatchEvent(Object.assign(new Event('keydown', { cancelable: true }), { key, ...props }));
  key('b', { ctrlKey: true });
  assert.equal(input.value, '**one**');
  const toggle = document.querySelector('[data-preview]');
  toggle.click();
  assert.equal(input.hidden, true);
  assert.equal(document.querySelector('.md-preview strong').textContent, 'one');
  toggle.click();
  assert.equal(input.value, '**one**');
  key('b', { ctrlKey: true });
  assert.equal(input.value, 'one');
  input.value = '1. one';
  input.setSelectionRange(6, 6);
  key('Enter', { isComposing: true });
  assert.equal(input.value, '1. one');
  key('Enter');
  assert.equal(input.value, '1. one\n2. ');
  key('Enter');
  assert.equal(input.value, '1. one\n');
});
