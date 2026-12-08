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
});

test('the edit dialog saves only the target text and cancel keeps the task unchanged', async () => {
  const editor = await readFile(new URL('../src/features/documents/todo-editor.ts', import.meta.url), 'utf8');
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
  const todo = { id: 7, text: 'Original', completed: true, createdAt: 42 };
  const calls = [];
  let succeed;
  const exports = {}, saved = [];
  function invoke(name, args) { calls.push([name, args.id, args.text]); return new Promise(resolve => { succeed = resolve; }); }
  vm.runInNewContext(compile(editor), { document, exports, require: () => ({
    invoke, h: text => text, t: text => text, svgIcon: () => '',
    todoImageStrip: () => '', loadTodoThumbnails: () => {}, releaseTodoImages: () => {},
    todoImagePayload: images => images,
  }) });
  const open = () => { exports.openTodoEditor(app, todo, item => saved.push([item.id, item.text])); return app.querySelector('dialog[open]'); };
  let dialog = open();
  dialog.querySelector('textarea').value = 'Cancelled draft';
  dialog.querySelector('[data-close-editor]').click();
  assert.equal(app.querySelector('dialog'), null);
  assert.equal(calls.length, 0);

  dialog = open();
  assert.equal(dialog.querySelector('textarea').value, 'Original');
  dialog.querySelector('textarea').value = 'Updated';
  const submit = () => dialog.querySelector('form').dispatchEvent(new Event('submit', { cancelable: true }));
  submit();
  submit();
  assert.deepEqual(calls, [['save_todo_with_images', 7, 'Updated']]);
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
