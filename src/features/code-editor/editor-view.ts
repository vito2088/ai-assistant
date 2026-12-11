import { h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import type { EditorDocument } from './editor-documents';
import type { EditorProject } from './editor-projects';

export function editorLayout() {
  return `<aside class="workspace-secondary code-secondary" aria-label="${h('编辑器侧栏')}">
    <nav class="code-tabs"></nav>
    <section class="code-explorer" aria-labelledby="code-project-title">
      <div class="code-explorer-header">
        <strong id="code-project-title">${h('项目文件')}</strong>
        <div>
          <button type="button" data-code-action="folder" title="${h('添加项目文件夹')}" aria-label="${h('添加项目文件夹')}">${svgIcon('folder')}</button>
          <button type="button" data-code-action="new-file" title="${h('新建文件')}" aria-label="${h('新建文件')}" disabled>${svgIcon('add')}</button>
          <button type="button" data-code-action="refresh" title="${h('刷新文件树')}" aria-label="${h('刷新文件树')}" disabled>${svgIcon('refresh')}</button>
        </div>
      </div>
      <div class="code-tree"></div>
    </section>
  </aside>
  <section class="code-main" aria-label="${h('代码编辑器')}">
    <div class="code-toolbar" hidden>
      <b class="code-current-file"></b>
      <button type="button" data-code-action="reload" aria-label="${h('从磁盘重新读取')}" title="${h('从磁盘重新读取')}">${svgIcon('refresh')}</button>
      <button type="button" class="code-save" data-code-action="save">${h('保存')}</button>
    </div>
    <p class="code-message" role="status" hidden></p>
    <div class="code-editor-area">
      <div class="code-empty">
        <span aria-hidden="true">${svgIcon('code')}</span>
        <strong class="code-empty-text">${h('添加文件夹开始编辑')}</strong>
        <button type="button" class="primary" data-code-action="folder">${h('添加项目文件夹')}</button>
      </div>
    </div>
    <div class="code-statusbar" hidden><span class="code-cursor"></span><span class="code-encoding"></span></div>
  </section>`;
}

export function updateEditorControls(
  root: HTMLElement, project: EditorProject | undefined, doc: EditorDocument | undefined, choosing: boolean, message: string,
) {
  const region = root.querySelector<HTMLElement>('.code-message')!;
  if (region.textContent !== message) region.textContent = message;
  region.hidden = !message;
  root.querySelectorAll<HTMLButtonElement>('[data-code-action="folder"]').forEach(button => { button.disabled = choosing; });
  for (const action of ['refresh', 'new-file']) root.querySelector<HTMLButtonElement>(`[data-code-action="${action}"]`)!.disabled = !project;
  const create = root.querySelector<HTMLButtonElement>('[data-code-action="new-file"]')!;
  create.title = project ? t('在 {0} 中新建文件', [project.name]) : t('新建文件');
  create.setAttribute('aria-label', create.title);
  root.querySelector<HTMLElement>('.code-empty')!.hidden = !!doc;
  root.querySelector('.code-empty-text')!.textContent = t(project ? '从文件树选择文件' : '添加文件夹开始编辑');
  root.querySelector<HTMLButtonElement>('.code-empty [data-code-action="folder"]')!.hidden = !!project;
  root.querySelector<HTMLElement>('.code-toolbar')!.hidden = !doc;
  root.querySelector<HTMLElement>('.code-statusbar')!.hidden = !doc;
  if (!doc) return;
  const current = root.querySelector<HTMLElement>('.code-current-file')!;
  current.textContent = `${doc.project.name} / ${doc.path}`;
  current.title = current.textContent;
  const save = root.querySelector<HTMLButtonElement>('[data-code-action="save"]')!;
  save.disabled = !doc.dirty || doc.saving;
  save.textContent = t(doc.saving ? '保存中…' : '保存');
  root.querySelector<HTMLButtonElement>('[data-code-action="reload"]')!.disabled = doc.saving;
  updateCursor(root, doc);
  root.querySelector('.code-encoding')!.textContent = `${doc.file.bom ? 'UTF-8 BOM' : 'UTF-8'} · ${doc.file.ending.toUpperCase()}`;
}

export function updateCursor(root: HTMLElement, doc: EditorDocument) {
  const { doc: text, selection } = doc.editor.view.state;
  const cursor = text.lineAt(selection.main.head);
  root.querySelector('.code-cursor')!.textContent = t('行 {0}，列 {1}', [cursor.number, selection.main.head - cursor.from + 1]);
}

export function newFileDialog(project: EditorProject, create: (path: string) => Promise<string>) {
  return new Promise<string | null>(resolve => {
    const dialog = document.createElement('dialog');
    dialog.className = 'code-new-file';
    dialog.setAttribute('aria-labelledby', 'code-new-file-title');
    dialog.innerHTML = `<form><h2 id="code-new-file-title">${h('在 {0} 中新建文件', [project.name])}</h2>
      <label>${h('项目内的相对路径')}<input name="project-path" placeholder="src/example.ts" spellcheck="false" required autofocus></label>
      <p class="code-new-error" role="alert"></p>
      <div><button type="button">${h('取消')}</button><button type="submit" class="primary">${h('创建')}</button></div>
    </form>`;
    const form = dialog.querySelector('form')!;
    const input = form.querySelector('input')!;
    const buttons = Array.from(form.querySelectorAll('button'));
    let creating = false;
    let created: string | null = null;
    buttons[0].addEventListener('click', () => dialog.close());
    dialog.addEventListener('cancel', event => { if (creating) event.preventDefault(); });
    dialog.addEventListener('close', () => { dialog.remove(); resolve(created); }, { once: true });
    form.addEventListener('submit', async event => {
      event.preventDefault();
      if (creating) return;
      const raw = input.value;
      const path = navigator.userAgent.includes('Windows') ? raw.replaceAll('\\', '/') : raw;
      creating = true;
      for (const control of [input, ...buttons]) control.disabled = true;
      try {
        created = await create(path);
        dialog.close();
      } catch (error) {
        dialog.querySelector('.code-new-error')!.textContent = t('无法创建文件：{0}', [t(String(error))]);
      } finally {
        creating = false;
        for (const control of [input, ...buttons]) control.disabled = false;
        if (dialog.open) input.focus();
      }
    });
    document.body.append(dialog);
    dialog.showModal();
  });
}
