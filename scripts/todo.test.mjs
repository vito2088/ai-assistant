import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import vm from 'node:vm';
import { parseHTML } from 'linkedom';
import ts from 'typescript';

const compile = source => ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
}).outputText;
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
    ...timeline, svgIcon: () => '', todoImageStrip: () => '', getLocale: () => 'en',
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
  assert.equal(filtered.querySelector('[data-todo-drop="1"]'), null);
  assert.equal(filtered.querySelector('[data-todo-drop="3"]'), null);
  const tag = filtered.querySelector('[data-todo-drop="2"] .todo-tag');
  assert.equal(tag.textContent, '<Work>');
  assert.equal(tag.dataset.tagColor, 'custom');
  assert.equal(tag.style.getPropertyValue('--tag-bg'), '#204ee4');
  assert.equal(tag.style.getPropertyValue('--tag-ink'), '#fff');
  assert.equal(filtered.querySelector('#todo-form .todo-tag').style.getPropertyValue('--tag-bg'), '#204ee4');
  assert.equal(filtered.querySelector('[data-todo-drag]'), null);
  assert.equal(filtered.querySelectorAll('#todo-form input[checked]').length, 2);
  assert.equal(render('all').querySelectorAll('.todo-row').length, 3);
  assert.equal(render('untagged').querySelector('.todo-row .todo-text').textContent, 'Parent');
  assert.match(render(99).querySelector('.empty').textContent, /没有符合标签筛选的待办/);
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
  form.querySelector('option').setAttribute('selected', '');
  form.querySelector('#todo-tag-name').value = 'Orders';
  chooseColor(form, 'blue');
  await submit(form);
  assert.deepEqual(sent[1], ['update_todo_tag', { id: 7, name: 'Orders', color: 'blue' }]);
  assert.equal(saved[1].color, 'blue');

  form = open([saved[1]]);
  form.querySelector('option').setAttribute('selected', '');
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
  function invoke(name, args) { calls.push([name, args.id, args.text, Array.from(args.tagIds)]); return new Promise(resolve => { succeed = resolve; }); }
  const i18n = { h: text => text, t: text => text, escapeHtml: text => text };
  vm.runInNewContext(compile(tagsSource), { exports: tagApi, require: () => i18n });
  vm.runInNewContext(compile(editor), { document, exports, require: () => ({
    ...i18n, ...tagApi,
    invoke, svgIcon: () => '',
    todoImageStrip: () => '', loadTodoThumbnails: () => {}, releaseTodoImages: () => {},
    todoImagePayload: images => images,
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
  assert.deepEqual(calls, [['save_todo_with_images', 7, 'Updated', [2]]]);
  assert.equal(saved.length, 0);
  succeed({ ...todo, text: 'Updated', imageIds: [] });
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(app.querySelector('dialog'), null);
  assert.deepEqual(saved, [[7, 'Updated']]);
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
  const revoked = [];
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
    document, exports: images, require: () => api,
    createImageBitmap: async () => ({ width: 200, height: 100, close() {} }),
    FileReader: class {
      readAsDataURL() { this.result = png; this.onload(); }
    },
    URL: { createObjectURL: () => 'blob:preview', revokeObjectURL: url => revoked.push(url) },
  });
  vm.runInNewContext(compile(editorSource), { document, exports: editor, require: () => ({ ...api, ...images }) });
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
    todoImagePayload: images => images,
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
