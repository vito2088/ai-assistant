import { readFile } from 'node:fs/promises';
import assert from 'node:assert/strict';
import { test } from 'node:test';
import ts from 'typescript';
import vm from 'node:vm';

const source = await readFile(new URL('../src/features/settings/feature-visibility.ts', import.meta.url), 'utf8');
const { outputText } = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 } });
const { featureGroups, parseVisibility, groupState, setFeatureVisible, visiblePages, availablePage } = await import(`data:text/javascript;base64,${Buffer.from(outputText).toString('base64')}`);
const orderSource = await readFile(new URL('../src/features/settings/feature-order.ts', import.meta.url), 'utf8');
const orderExports = {};
vm.runInNewContext(ts.transpileModule(orderSource, { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } }).outputText, { exports:orderExports, require:()=>({featureGroups}), structuredClone });
const {parseFeatureOrder, orderedGroups, moveFeature} = orderExports;

test('Codex gets its own sidebar slot next to AI in legacy layouts and can be hidden separately',()=>{
  const order=parseFeatureOrder('{"groups":["tools","ai","document"]}');
  assert.equal(order.groups.slice(0,4).join(','),'tools,ai,codex,document');
  assert.equal(parseFeatureOrder('{"groups":["codex","tools","ai"]}').groups[0],'codex');
  const noAI=visiblePages(parseVisibility('{"aiChat":false}'));
  assert.ok(noAI.includes('codex')&&!noAI.includes('ai'));
  const noCodex=visiblePages(parseVisibility('{"codexChats":false}'));
  assert.ok(noCodex.includes('ai')&&!noCodex.includes('codex'));
});

test('ordering restores defaults, repairs duplicate/unknown ids and keeps children in their own groups', () => {
  const defaults=parseFeatureOrder(null);
  const moved=moveFeature(defaults,'tools','ai');
  assert.equal(moved.groups[0],'tools');
  const child=moveFeature(moved,'reminder','screenshot');
  assert.equal(orderedGroups(child)[0].children[0].id,'reminder');
  assert.equal(JSON.stringify(moveFeature(child,'reminder','note')),JSON.stringify(child));
  assert.equal(JSON.stringify(parseFeatureOrder(JSON.stringify(child))),JSON.stringify(child));
  const repaired=parseFeatureOrder('{"groups":["tools","tools","settings"],"children":{"document":["note","note","reminder"]}}');
  assert.equal(repaired.groups.length,defaults.groups.length);
  assert.equal(repaired.children.document.join(','),'note,todo');
  assert.equal(parseFeatureOrder('{broken').groups.join(','),defaults.groups.join(','));
});

test('legacy timer and reminder visibility merge into one reminder entry', () => {
  assert.equal(parseVisibility('{"timer":true,"reminder":false}').reminder, true);
  assert.equal(parseVisibility('{"timer":false,"reminder":false}').reminder, false);
  assert.equal(parseVisibility('{"timer":false}').reminder, false);
  assert.equal(parseVisibility('{"reminder":false}').reminder, false);
  assert.equal(Object.hasOwn(parseVisibility('{"timer":true}'), 'timer'), false);
});

test('existing users and invalid preferences retain available features', () => {
  for (const value of [null, '', '{broken', 'null', '[]', 'false']) {
    assert.equal(Object.values(parseVisibility(value)).every(Boolean), true);
  }
  const restored = parseVisibility('{"todo":false,"note":"false","unknown":false}');
  assert.equal(restored.todo, false);
  assert.equal(restored.note, true);
  assert.equal(restored.recording, true);
  assert.equal(restored.colorPicker, true);
  assert.equal(restored.screenOff, true);
  assert.equal(restored.drawing, true);
  assert.equal(Object.hasOwn(restored, 'unknown'), false);
});

test('a previously hidden tools group stays hidden when the screen-off launcher is added', () => {
  const saved = { screenshot: false, recording: false, calculator: false, reminder: false, colorPicker: false };
  assert.equal(parseVisibility(JSON.stringify(saved)).screenOff, false);
  assert.equal(parseVisibility(JSON.stringify(saved)).drawing, false);
  assert.equal(parseVisibility(JSON.stringify(saved)).diskCleanup, false);
  assert.equal(parseVisibility(JSON.stringify({ ...saved, screenOff: true })).screenOff, true);
});

test('only Windows counts the screen-off launcher among available tools', () => {
  const { outputText: commonJs } = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } });
  const saved = JSON.stringify({ screenshot: false, recording: false, calculator: false, reminder: false, colorPicker: false, screenOff: true });
  for (const [userAgent, visible] of [['Mozilla/5.0 (Windows NT 10.0)', true], ['Mozilla/5.0 (Macintosh)', false]]) {
    const exports = {};
    vm.runInNewContext(commonJs, { exports, navigator: { userAgent } });
    assert.equal(exports.isFeatureAvailable('screenOff'), visible);
    assert.equal(exports.isFeatureAvailable('diskCleanup'), visible);
    assert.equal(exports.groupState(exports.parseVisibility(saved), 'tools').visible, visible);
  }
});

test('parent selection, partial selection, and child restoration stay consistent', () => {
  for (const group of featureGroups) {
    const original = parseVisibility(null);
    const partial = setFeatureVisible(original, group.children[0].id, false);
    assert.deepEqual(groupState(partial, group.id), { checked: false, partial: group.children.length > 1, visible: group.children.length > 1 });
    assert.equal(original[group.children[0].id], true);
    const hidden = setFeatureVisible(partial, group.id, false);
    assert.equal(visiblePages(hidden).includes(group.id), false);
    const restored = setFeatureVisible(hidden, group.children[0].id, true);
    assert.equal(visiblePages(restored).includes(group.id), true);
    assert.deepEqual(setFeatureVisible(hidden, group.id, true), original);
  }
});

test('settings cannot be hidden, including when every feature is disabled', () => {
  let state = parseVisibility(null);
  for (const group of featureGroups) state = setFeatureVisible(state, group.id, false);
  assert.deepEqual(visiblePages(state), ['settings']);
  assert.equal(availablePage(state, 'document'), 'settings');
  assert.deepEqual(setFeatureVisible(state, 'settings', false), state);
  assert.equal(featureGroups.some(group => group.id === 'settings'), false);
  assert.deepEqual(parseVisibility(JSON.stringify(state)), state);
  state = setFeatureVisible(state, 'project', true);
  assert.equal(availablePage(state, 'document'), 'workbench');
  assert.equal(availablePage(state, 'settings'), 'settings');
});

test('project management renders the current computer directly and searches by path', async () => {
  const source = await readFile(new URL('../src/features/workbench/project-view.ts', import.meta.url), 'utf8');
  const { outputText } = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } });
  const exports = {};
  vm.runInNewContext(outputText, {
    exports, require: () => ({ h: s => s, t: s => s, escapeHtml: s => s, svgIcon: () => '', projectOpenActions: () => '' }),
  });
  const html = exports.projectManagementPage({
    computers: [{ id: 'local', isCurrent: true, name: 'Desktop', platform: 'windows' }],
    selectedComputerId: 'local', search: 'SOURCE', projectHeads: new Map(),
    projects: [
      { id: 1, computerId: 'local', target: 'D:/source/a', name: 'Alpha' },
      { id: 2, computerId: 'remote', target: 'D:/source/b', name: 'Beta' },
      { id: 3, computerId: 'local', target: 'D:/other', name: 'Gamma' },
    ],
  });
  assert.match(html, /添加项目/);
  assert.match(html, /Alpha/);
  assert.doesNotMatch(html, /工作台|应用|workbench-section|Beta|Gamma/);
  const form = exports.projectForm({ name: '', target: '', editor: '' });
  assert.match(form, /项目文件夹/);
  assert.match(form, /draft-editor/);
});

test('project management ignores legacy app visibility and keeps project order', () => {
  const group = featureGroups.find(item => item.id === 'workbench');
  assert.equal(group.label, '项目管理');
  assert.deepEqual(group.children.map(item => item.id), ['project']);
  const hidden = parseVisibility('{"app":true,"project":false}');
  assert.equal(visiblePages(hidden).includes('workbench'), false);
  assert.equal(Object.hasOwn(hidden, 'app'), false);
  const order = parseFeatureOrder('{"groups":["workbench"],"children":{"workbench":["app","project"]}}');
  assert.equal(order.groups[0], 'workbench');
  assert.equal(order.children.workbench.join(','), 'project');
});
