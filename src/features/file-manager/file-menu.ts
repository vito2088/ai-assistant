import { h } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import type { FileEntry } from './file-api';
import { supportsRecycle, type FileAction } from './file-operations';
import { previewFormat } from './preview-formats';

type ContextAction = FileAction | 'favorite' | 'unfavorite' | 'editor' | 'system' | 'rename' | 'preview' | 'create-file' | 'refresh';

const actions = {
  'copy-entry': { label: '复制', icon: 'copy' },
  'cut-entry': { label: '剪切', icon: 'cut' },
  paste: { label: '粘贴', icon: 'paste' },
  compress: { label: '压缩为 ZIP', icon: 'archive' },
  extract: { label: '解压 ZIP', icon: 'archive' },
  editor: { label: '用内置编辑器打开', icon: 'code' },
  system: { label: '用系统打开', icon: 'expand' },
  preview: { label: '预览', icon: 'file' },
  rename: { label: '重命名', icon: 'edit' },
  delete: { label: '移入回收站', icon: 'close' },
  'create-file': { label: '新建文件', icon: 'add' },
  refresh: { label: '刷新', icon: 'refresh' },
  favorite: { label: '收藏文件夹', icon: 'bookmark' },
  unfavorite: { label: '取消收藏', icon: 'bookmark' },
} as const;

export function fileActionButton(action: FileAction) {
  const { label, icon } = actions[action];
  return `<button type="button" data-files="${action}" title="${h(label)}" aria-label="${h(label)}">${svgIcon(icon)}</button>`;
}

export class FileMenu {
  private element = document.createElement('div');

  constructor(private readonly root: HTMLElement) {
    this.element.className = 'files-context-menu';
    this.element.popover = 'auto';
    this.element.setAttribute('role', 'menu');
    this.element.setAttribute('aria-label', h('文件操作'));
    this.element.tabIndex = -1;
    this.element.addEventListener('keydown', event => {
      if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
      const items = Array.from(this.element.querySelectorAll<HTMLButtonElement>('button:not(:disabled)'));
      if (!items.length) return;
      event.preventDefault();
      const current = items.indexOf(document.activeElement as HTMLButtonElement);
      const next = current < 0 ? 0 : (current + (event.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length;
      items[next].focus();
    });
  }

  dismiss() {
    if (this.isOpen) this.element.hidePopover();
  }

  get isOpen() { return this.element.matches(':popover-open'); }

  open(event: MouseEvent, entries: FileEntry[], directory: boolean, canPaste: boolean, favorite: boolean, run: (action: ContextAction) => void) {
    this.dismiss();
    const options: ContextAction[] = directory ? ['paste'] : [];
    if (!entries.length) {
      options.unshift('refresh');
      if (directory) options.unshift('create-file');
    }
    if (entries.length) options.unshift('copy-entry', 'cut-entry', 'rename', 'compress');
    if (entries.length === 1) options.unshift('editor', 'system');
    if (entries.length === 1 && entries[0].directory) options.push(favorite ? 'unfavorite' : 'favorite');
    if (entries.length === 1 && !entries[0].directory && previewFormat(entries[0].name)) options.unshift('preview');
    if (entries.length && entries.every(entry => !entry.directory && /\.zip$/i.test(entry.name))) options.push('extract');
    if (entries.length && supportsRecycle()) options.push('delete');
    this.element.innerHTML = options.map(action => {
      const { label, icon } = actions[action];
      return `<button role="menuitem" type="button" data-file-action="${action}" ${action === 'paste' && !canPaste ? 'disabled' : ''}>${svgIcon(icon)}${h(label)}</button>`;
    }).join('');
    this.element.onclick = event => {
      const button = (event.target as Element).closest<HTMLButtonElement>('[data-file-action]');
      if (!button || button.disabled) return;
      this.dismiss();
      run(button.dataset.fileAction as ContextAction);
    };
    if (this.element.parentElement !== this.root) this.root.append(this.element);
    this.element.showPopover();
    const anchor = (event.target as Element).getBoundingClientRect();
    const x = event.clientX || anchor.left;
    const y = event.clientY || anchor.bottom;
    this.element.style.left = `${Math.max(6, Math.min(x, innerWidth - this.element.offsetWidth - 6))}px`;
    this.element.style.top = `${Math.max(6, Math.min(y, innerHeight - this.element.offsetHeight - 6))}px`;
    (this.element.querySelector<HTMLButtonElement>('button:not(:disabled)') ?? this.element).focus({ preventScroll: true });
  }
}
