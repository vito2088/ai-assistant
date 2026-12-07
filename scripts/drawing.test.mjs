import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import vm from 'node:vm';
import { parseHTML } from 'linkedom';
import ts from 'typescript';

const { outputText } = ts.transpileModule(await readFile(new URL('../src/features/tools/drawing.ts', import.meta.url), 'utf8'), {
  compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
});

test('drawing retains history after remounting and exports the committed canvas once', async () => {
  const { document, Event } = parseHTML('<main></main>');
  const surfaces = [];
  const createElement = document.createElement.bind(document);
  document.createElement = name => {
    const element = createElement(name);
    if (name === 'canvas') {
      const calls = [];
      const context = { canvas: element };
      for (const method of ['fillRect', 'drawImage', 'beginPath', 'arc', 'fill', 'stroke', 'rect', 'moveTo', 'lineTo']) {
        context[method] = (...args) => calls.push([method, ...args]);
      }
      element.getContext = () => context;
      element.getBoundingClientRect = () => ({ left: 20, top: 40, width: 640, height: 400 });
      element.setPointerCapture = () => {};
      element.toBlob = (callback, type) => callback(new Blob(['drawing'], { type }));
      surfaces.push(calls);
    }
    return element;
  };
  const strings = { getLocale: () => 'zh-CN', t: key => key, h: key => key };
  const exports = {};
  vm.runInNewContext(outputText, { document, exports, require: () => ({ ...strings, captureIcon: () => '' }) });
  const files = [], notices = [];
  let completeSave;
  const drawing = new exports.DrawingTool(blob => {
    files.push(blob);
    return new Promise(resolve => { completeSave = resolve; });
  }, notice => notices.push(notice));
  const mount = () => {
    const slot = document.createElement('section');
    document.querySelector('main').replaceChildren(slot);
    drawing.mount(slot);
    return slot;
  };
  let slot = mount();
  const canvas = slot.querySelector('canvas');
  const click = action => slot.querySelector(`[data-drawing-action="${action}"]`).click();
  const pointer = (type, clientX, clientY) => canvas.dispatchEvent(Object.assign(new Event(type), {
    pointerId: 1, button: 0, clientX, clientY,
  }));
  pointer('pointerdown', 25, 45);
  pointer('pointermove', 80, 85);
  slot = mount();
  assert.equal(slot.querySelector('canvas'), canvas);
  pointer('pointerup', 100, 100);
  assert.deepEqual(surfaces[1].find(call => call[0] === 'moveTo'), ['moveTo', 10, 10]);
  assert.deepEqual(surfaces[1].filter(call => call[0] === 'lineTo').at(-1), ['lineTo', 160, 120]);

  click('clear');
  assert.equal(slot.querySelector('[data-drawing-action="save"]').disabled, true);
  click('undo');
  assert.equal(slot.querySelector('[data-drawing-action="save"]').disabled, false);
  click('save');
  click('save');
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(files.length, 1);
  assert.equal(files[0].type, 'image/png');
  completeSave(true);
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(notices, ['绘画已保存']);
});
