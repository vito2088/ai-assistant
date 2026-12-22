import { readFile } from 'node:fs/promises';
import assert from 'node:assert/strict';
import { test } from 'node:test';
import vm from 'node:vm';
import ts from 'typescript';

async function load(name, bindings = {}) {
  const source = await readFile(new URL(`../src/${name}.ts`, import.meta.url), 'utf8');
  const { outputText } = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } });
  const exports = {};
  vm.runInNewContext(outputText, { exports, ...bindings });
  return exports;
}
const { translations } = await load('shared/locales');
const storage = new Map();
const document = { documentElement: { lang: '' } };
const i18n = await load('shared/i18n', { require: () => ({ translations }), document,
  localStorage: { getItem: key => storage.get(key), setItem: (key, value) => storage.set(key, value) },
});

test('language switching persists cache, updates document language and safely falls back', () => {
  i18n.setLocale('en');
  assert.equal(i18n.t('设置'), 'Settings');
  assert.equal(document.documentElement.lang, 'en');
  assert.equal(storage.get('ui_language'), 'en');
  i18n.setLocale('es');
  assert.equal(i18n.t('设置'), 'Ajustes');
  assert.equal(i18n.t('user-defined-model'), 'user-defined-model');
  i18n.setLocale('invalid');
  assert.equal(i18n.getLocale(), 'zh-CN');
  assert.equal(i18n.t('设置'), '设置');
});

test('interpolation preserves user text and escapes markup without recursively interpreting placeholders', () => {
  i18n.setLocale('en');
  const userText = '设置 <img src=x> {1}';
  assert.equal(i18n.t('添加{0}', [userText]), `Add ${userText}`);
  assert.equal(i18n.h('添加{0}', [userText]), 'Add 设置 &lt;img src=x&gt; {1}');
  i18n.setLocale('zh-CN');
});

test('all static UI messages have both translations and preserve interpolation arguments', async () => {
  const params = text => [...text.matchAll(/\{\d+\}/g)].map(m => m[0]).sort();
  for (const [key, entry] of Object.entries(translations)) {
    for (const language of ['en', 'es']) {
      assert.ok(entry[language]?.trim(), `${key}: ${language}`);
      assert.deepEqual(params(entry[language]), params(key), `${key}: ${language}`);
    }
  }
  const moduleSources = ['features/ai/codex-panel', 'features/ai/codex-chat', 'app/sidebar-metrics', 'app/quick-access', 'features/browser/browser', 'features/browser/browser-view', 'features/browser/bookmarks', 'features/browser/history', 'features/file-manager/file-manager',
    'features/file-manager/folder-view', 'features/file-manager/folder-favorites', 'features/file-manager/file-view', 'features/file-manager/volume-view',
    'features/file-manager/location-picker', 'features/file-manager/file-menu', 'features/file-manager/file-operations', 'features/file-manager/paste-conflicts',
    'features/file-manager/file-preview', 'features/file-manager/preview-pdf', 'features/file-manager/preview-table',
    'features/file-manager/directory-navigation', 'features/file-manager/file-picker', 'features/file-manager/file-picker-dialog',
    'features/file-manager/file-picker-view', 'features/file-manager/recycle-bin', 'features/file-manager/batch-rename',
    'features/apps/apps-workspace', 'features/tasks/task-center', 'shared/workspace-tabs',
    'features/code-editor/code-editor', 'features/code-editor/editor-documents', 'features/code-editor/editor-engine',
    'features/code-editor/editor-page', 'features/code-editor/editor-projects', 'features/code-editor/editor-tree', 'features/code-editor/editor-view',
    'features/workbench/project-view', 'features/workbench/project-open-actions', 'features/documents/notes-dialog', 'features/documents/markdown', 'features/documents/todo-details'];
  for (const name of ['app/bootstrap', 'app/main', 'features/terminal/terminal', 'shared/app-dialog', 'features/ai/ai-connection', 'features/tools/tools', 'features/tools/drawing', 'features/tools/disk-cleanup', 'features/tools/color-picker', 'features/ai/ai', 'features/ai/ai-tool-state', 'features/ai/ai-workspace', 'features/capture/system-capture-editor', 'features/capture/capture-pin', 'features/settings/settings-editor', 'features/capture/capture-translation', 'features/settings/about', 'features/documents/todo-view', 'features/documents/todo-images', 'features/documents/todo-editor', 'features/documents/notes-view', 'features/workbench/project-git', 'features/workbench/project-git-status', 'features/ai/main-ai', ...moduleSources]) {
    const source = await readFile(new URL(`../src/${name}.ts`, import.meta.url), 'utf8');
    const ast = ts.createSourceFile(name, source, ts.ScriptTarget.Latest, true);
    function visit(node) {
      if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && ['t', 'tr', 'h'].includes(node.expression.text)) {
        const key = node.arguments[0];
        if (key && ts.isStringLiteral(key) && /[\u4e00-\u9fff]/.test(key.text)) assert.ok(translations[key.text], `${name}: ${key.text}`);
      }
      ts.forEachChild(node, visit);
    }
    visit(ast);
  }
});
