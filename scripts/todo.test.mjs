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
  vm.runInNewContext(compile(editor), { document, exports, require: () => ({ invoke, h: text => text, t: text => text, svgIcon: () => '' }) });
  const open = () => { exports.openTodoEditor(app, todo, (id, text) => saved.push([id, text])); return app.querySelector('dialog[open]'); };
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
  assert.deepEqual(calls, [['update_todo', 7, 'Updated']]);
  assert.equal(saved.length, 0);
  succeed('Updated');
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(app.querySelector('dialog'), null);
  assert.deepEqual(saved, [[7, 'Updated']]);
});
