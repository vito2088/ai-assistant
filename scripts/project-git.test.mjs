import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import ts from 'typescript';
import { parseHTML } from 'linkedom';

async function compile(name) {
  const source = await readFile(new URL(`../src/${name}.ts`, import.meta.url), 'utf8');
  return ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } }).outputText;
}
const source = await compile('features/workbench/project-git');
const i18n = {};
vm.runInNewContext(await compile('shared/i18n'), { exports: i18n, require: () => ({ translations: {} }) });

async function fixture(names, switchBranch = async () => null) {
  const { window, document } = parseHTML('<html><body></body></html>');
  const { HTMLElement, Event } = window;
  HTMLElement.prototype.showModal = function () { this.open = true; };
  HTMLElement.prototype.close = function () { this.open = false; this.dispatchEvent(new Event('close')); };
  HTMLElement.prototype.scrollIntoView = function () {};
  const branches = names.map(name => {
    const remote = name.startsWith('origin/');
    return { name, remote, reference: `refs/${remote ? 'remotes' : 'heads'}/${name}` };
  });
  const calls = [];
  async function invoke(command, args) {
    if (command === 'project_git_branches') return { head: { name: 'main', detached: false }, branches };
    if (command === 'project_git_update') {
      assert.equal(args.action, 'fetch');
      branches.push({name:'origin/dev-new', reference:'refs/remotes/origin/dev-new', remote:true});
      return { added: 1, updated: 0, failed: [], succeeded: true };
    }
    assert.equal(command, 'switch_project_branch');
    calls.push(args.reference);
    return switchBranch();
  }
  const exports = {};
  vm.runInNewContext(source, { document, HTMLElement, exports, require: name => {
    if (name === '@tauri-apps/api/core') return { invoke };
    if (name === '../../shared/i18n') return i18n;
    return { svgIcon: () => '' };
  } });
  await exports.openProjectBranches(3, 'project', () => {}, async () => {});
  const get = selector => document.querySelector(selector);
  const input = get('input');
  const search = text => { input.value = text; input.dispatchEvent(new Event('input')); };
  const key = (key, isComposing = false) => input.dispatchEvent(Object.assign(new Event('keydown', { cancelable: true }), { key, isComposing }));
  const submit = () => get('form').dispatchEvent(new Event('submit', { cancelable: true }));
  const selected = () => get('[aria-selected=true]')?.textContent;
  return { get, calls, search, key, submit, selected, input, document };
}

test('a large branch list searches locally, ranks exact matches first and clears without switching', async () => {
  const f = await fixture(['main', ...Array.from({ length: 1000 }, (_, i) => 'feature/task-' + i),
    'daping-dev', 'Dev', 'dev', 'origin/dev-app', 'origin/fix/登录', 'feat/<img>']);
  assert.equal(f.get('[type=submit]').disabled, true);
  assert.equal(f.get('img'), null);
  assert.equal(f.document.querySelectorAll('[role=option]').length, 1007);
  f.search('dev');
  assert.equal(f.selected(), 'dev');
  assert.equal(f.document.querySelectorAll('[role=group]').length, 2);
  assert.equal(f.get('[data-source=local] .branch-group-title').textContent, '本地分支3');
  assert.equal(f.get('[data-source=remote] .branch-group-title').textContent, '远程跟踪分支1');
  f.search(' 登录   FIX ');
  assert.equal(f.selected(), 'origin/fix/登录');
  assert.equal(f.get('[role=group]').dataset.source, 'remote');
  f.search('main');
  assert.match(f.get('[aria-disabled=true]').textContent, /main当前分支/);
  assert.equal(f.get('[type=submit]').disabled, true);
  f.search('no-such-branch');
  assert.equal(f.get('.branch-results p').hidden, false);
  assert.equal(f.get('[type=submit]').disabled, true);
  f.submit();
  f.key('Escape');
  assert.equal(f.input.value, '');
  assert.equal(f.selected(), undefined);
  assert.deepEqual(f.calls, []);
});

test('an exact remote match with an existing local branch never selects a different branch on enter', async () => {
  const f = await fixture(['main', 'dev', 'origin/dev', 'origin/dev-next']);
  f.search('origin/dev');
  assert.equal(f.selected(), undefined);
  assert.equal(f.get('[type=submit]').disabled, true);
  f.get('[role=option][aria-disabled=true] bdi').click();
  f.submit();
  assert.deepEqual(f.calls, []);
  f.key('ArrowDown');
  assert.equal(f.selected(), 'origin/dev-next');
});

test('remote and local branches with the same short name stay visible, fetch retains the search', async () => {
  const f = await fixture(['main','dev','origin/main','origin/dev']);
  f.search('dev');
  assert.equal(f.document.querySelectorAll('[role=option]').length, 2);
  assert.match(f.get('[data-source=remote] [role=option]').textContent, /origin\/dev已有同名本地分支/);
  f.get('.branch-fetch').click();
  await new Promise(setImmediate);
  assert.equal(f.input.value, 'dev');
  assert.match(f.get('.project-git-status').textContent, /新增 1 项，更新 0 项/);
  assert.equal(f.document.querySelectorAll('[role=option]').length, 3);
  assert.equal(f.get('[data-source=remote] [data-index]').textContent,'origin/dev-new');
  assert.equal(f.calls.length, 0);
});

test('arrows navigate across groups, skip IME input and submit the selected full reference once', async () => {
  const f = await fixture(['dev', 'origin/fix']);
  f.key('ArrowDown', true);
  assert.equal(f.selected(), undefined);
  f.key('ArrowDown');
  assert.equal(f.selected(), 'dev');
  f.key('ArrowUp');
  assert.equal(f.document.getElementById(f.input.getAttribute('aria-activedescendant')).textContent, 'origin/fix');
  f.submit();
  f.submit();
  assert.deepEqual(f.calls, ['refs/remotes/origin/fix']);
  await new Promise(resolve => setTimeout(resolve, 0));
  assert.equal(f.get('dialog'), null);
});

test('clicking a branch requires confirmation and failed switches preserve the filter and selection', async () => {
  const f = await fixture(['feature/one', 'feature/two'], async () => { throw new Error('local changes'); });
  f.search('feat');
  f.get('[data-index="1"] bdi').click();
  assert.equal(f.selected(), 'feature/two');
  assert.deepEqual(f.calls, []);
  f.submit();
  await new Promise(resolve => setTimeout(resolve, 0));
  assert.deepEqual(f.calls, ['refs/heads/feature/two']);
  assert.match(f.get('[role=alert]').textContent, /local changes/);
  assert.equal(f.get('[type=submit]').disabled, false);
  assert.equal(f.input.value, 'feat');
  assert.equal(f.selected(), 'feature/two');
});

test('fetch distinguishes unchanged, partial success and failed remotes', async () => {
  const exports = {};
  let result;
  vm.runInNewContext(source, { exports, require: () => ({ ...i18n, invoke: async () => result }) });
  result = { added: 0, updated: 0, failed: [], succeeded: true };
  assert.match(await exports.fetchUpdates(3), /无变化/);
  result.failed = [['mirror', '请检查网络、代理和远程地址']];
  assert.match(await exports.fetchUpdates(3), /无变化.*mirror.*网络/);
  result.succeeded = false;
  await assert.rejects(exports.fetchUpdates(3), /mirror.*网络/);
});
