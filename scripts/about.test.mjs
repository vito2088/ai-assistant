import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import vm from 'node:vm';
import ts from 'typescript';

const source = await readFile(new URL('../src/features/settings/about.ts', import.meta.url), 'utf8');
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
});

test('about checks on demand, prevents duplicates and offers the official release page after success or failure', async () => {
  const exports = {};
  const calls = [];
  let complete;
  let fail;
  vm.runInNewContext(outputText, { exports, require: () => ({
    escapeHtml: text => text,
    h: (text, args = []) => text.replace('{0}', args[0] ?? ''),
    svgIcon: () => '',
    invoke: command => { calls.push(command); return new Promise((resolve, reject) => { complete = resolve; fail = reject; }); },
  }) });
  const about = new exports.AboutSettings(() => {});
  assert.match(about.view('0.2.3'), /v0\.2\.3/);
  assert.equal(calls.length, 0);
  const check = about.checkForUpdate();
  await about.checkForUpdate();
  assert.deepEqual(calls, ['check_for_update']);
  assert.match(about.view('0.2.3'), /正在检查更新/);
  complete({ latestVersion: '0.2.10', available: true });
  await check;
  assert.match(about.view('0.2.3'), /发现新版本 v0\.2\.10/);

  const retry = about.checkForUpdate();
  fail('github_rate_limited');
  await retry;
  const markup = about.view('0.2.3');
  assert.match(markup, /GitHub 暂时限制了更新查询/);
  assert.match(markup, /https:\/\/github\.com\/vito2088\/ai-assistant\/releases\/latest/);
});
