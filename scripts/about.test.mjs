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
    robotMark: () => '',
    invoke: command => { calls.push(command); return new Promise((resolve, reject) => { complete = resolve; fail = reject; }); },
  }) });
  const about = new exports.AboutSettings(() => {}, async () => {});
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

function setupUpdate({ download, confirm, install, size = 1048576 }) {
  const exports = {};
  const calls = [];
  const progress = { innerHTML: '' };
  const translate = (text, args = []) => text.replace('{0}', args[0] ?? '');
  vm.runInNewContext(outputText, {
    exports, document: { querySelector: () => progress },
    require: () => ({
      h: translate, t: translate, escapeHtml: text => text, robotMark: () => '',
      Channel: class {},
      confirm: async (message, options) => {
        calls.push('confirm');
        assert.match(options.title, /已下载并校验 v0\.2\.4/);
        assert.equal(options.focusCancel, true);
        return confirm();
      },
      invoke: async (command, args) => {
        calls.push(command);
        if (command === 'check_for_update') return { latestVersion: '0.2.4', available: true, downloadSize: size };
        if (command === 'download_update') return download(args.onProgress);
        if (command === 'install_update') return install();
        assert.fail(command);
      },
    }),
  });
  const about = new exports.AboutSettings(() => {}, async () => { calls.push('beforeQuit'); });
  return { about, calls, progress, view: () => about.view('0.2.3') };
}

test('shows live progress, defers installation and only launches once after confirmation', async () => {
  let finish;
  let accept = false;
  const { about, calls, progress, view } = setupUpdate({
    download: channel => new Promise(resolve => {
      channel.onmessage(524288);
      finish = resolve;
    }),
    confirm: () => accept,
    install: () => {},
  });
  await about.checkForUpdate();
  assert.match(view(), /下载更新/);
  const download = about.downloadUpdate();
  await about.downloadUpdate();
  await about.checkForUpdate();
  await about.installUpdate();
  assert.deepEqual(calls, ['check_for_update', 'download_update']);
  assert.match(progress.innerHTML, /50% · 0.5 MiB \/ 1.0 MiB/);
  assert.match(view(), /<progress .*value="524288"/);
  finish();
  await download;
  assert.deepEqual(calls, ['check_for_update', 'download_update', 'confirm']);
  assert.match(view(), /立即安装/);
  accept = true;
  await Promise.all([about.installUpdate(), about.installUpdate()]);
  assert.deepEqual(calls.slice(3), ['confirm', 'beforeQuit', 'install_update']);
  assert.match(view(), /正在安装/);
  assert.doesNotMatch(view(), /已成功更新/);
});

test('failed downloads never prompt and failed verification before install requires another download', async () => {
  let attempts = 0;
  const { about, calls, view } = setupUpdate({
    download: () => { if (!attempts++) throw 'download_failed'; },
    confirm: () => true,
    install: () => { throw 'invalid_package'; },
  });
  await about.checkForUpdate();
  await about.downloadUpdate();
  assert.match(view(), /下载失败/);
  assert.deepEqual(calls, ['check_for_update', 'download_update']);
  await about.downloadUpdate();
  assert.match(view(), /更新包校验失败/);
  assert.match(view(), /重新下载/);
  assert.doesNotMatch(view(), /立即安装/);
});

test('missing package only offers manual download and cannot invoke the installer', async () => {
  const { about, calls, view } = setupUpdate({ size: null });
  await about.checkForUpdate();
  await about.downloadUpdate();
  await about.installUpdate();
  assert.match(view(), /请打开发布页手动下载/);
  assert.doesNotMatch(view(), /download-app-update/);
  assert.deepEqual(calls, ['check_for_update']);
});

test('failed installer launches can retry without a second download', async () => {
  let attempts = 0;
  const { about, calls, view } = setupUpdate({
    download: () => {},
    confirm: () => true,
    install: () => { if (!attempts++) throw 'install_failed'; },
  });
  await about.checkForUpdate();
  await about.downloadUpdate();
  assert.match(view(), /无法启动安装程序/);
  assert.match(view(), /立即安装/);
  await about.installUpdate();
  assert.equal(attempts, 2);
  assert.equal(calls.filter(command => command === 'download_update').length, 1);
  assert.match(view(), /正在安装/);
});
