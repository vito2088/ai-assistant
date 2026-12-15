import { escapeHtml as esc, h, t } from '../../shared/i18n';
import type { FileEntry } from './file-api';

export function batchRename(entries: FileEntry[]) {
  const dialog = document.createElement('dialog');
  dialog.className = 'files-name-dialog files-batch-rename';
  dialog.setAttribute('aria-labelledby', 'files-batch-title');
  dialog.innerHTML = `<form><h2 id="files-batch-title">${h('批量重命名')}</h2>
    <div class="files-rename-list">${entries.map(entry => `<label><span title="${esc(entry.name)}">${esc(entry.name)}</span><input name="filename" required value="${esc(entry.name)}"></label>`).join('')}</div>
    <p role="alert" class="files-name-error"></p>
    <div><button type="button" data-cancel>${h('取消')}</button><button type="submit" class="primary">${h('保存')}</button></div></form>`;
  return new Promise<{ entry: FileEntry; name: string }[] | null>(resolve => {
    let result: { entry: FileEntry; name: string }[] | null = null;
    dialog.querySelector('[data-cancel]')!.addEventListener('click', () => dialog.close());
    dialog.querySelector('form')!.addEventListener('submit', event => {
      event.preventDefault();
      const names = Array.from(dialog.querySelectorAll<HTMLInputElement>('input'), input => input.value);
      const keys = navigator.userAgent.includes('Windows') ? names.map(name => name.toLowerCase()) : names;
      if (new Set(keys).size !== keys.length) {
        dialog.querySelector('.files-name-error')!.textContent = t('新名称不能重复');
        return;
      }
      result = entries.map((entry, index) => ({ entry, name: names[index] })).filter(({ entry, name }) => entry.name !== name);
      dialog.close();
    });
    dialog.addEventListener('close', () => { dialog.remove(); resolve(result); }, { once: true });
    document.body.append(dialog);
    dialog.showModal();
  });
}
