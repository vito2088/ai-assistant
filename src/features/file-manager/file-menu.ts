import { h } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import type { FileEntry } from './file-api';
import { supportsRecycle, type FileAction } from './file-operations';
import { previewFormat } from './preview-formats';

type ContextAction = FileAction | 'open' | 'open-tab' | 'copy-path' | 'create' | 'favorite' | 'unfavorite' | 'editor' | 'system' | 'rename' | 'preview' | 'create-file' | 'refresh';

const actions = {
  open: { label: '打开', icon: 'folder' },
  'open-tab': { label: '在新标签中打开', icon: 'expand' },
  'copy-path': { label: '复制路径', icon: 'path' },
  create: { label: '新建文件夹', icon: 'folder' },
  'copy-entry': { label: '复制', icon: 'copy' },
  'cut-entry': { label: '剪切', icon: 'cut' },
  paste: { label: '粘贴', icon: 'paste' },
  compress: { label: '压缩为 ZIP', icon: 'archive' },
  extract: { label: '解压 ZIP', icon: 'archive' },
  editor: { label: '用内置编辑器打开', icon: 'code' },
  system: { label: '用系统打开', icon: 'expand' },
  preview: { label: '预览', icon: 'file' },
  rename: { label: '重命名', icon: 'edit' },
  delete: { label: '删除', icon: 'trash' },
  'create-file': { label: '新建文件', icon: 'add' },
  refresh: { label: '刷新', icon: 'refresh' },
  favorite: { label: '收藏文件夹', icon: 'bookmark' },
  unfavorite: { label: '取消收藏', icon: 'bookmark' },
} as const;

const shortcuts: Partial<Record<ContextAction, string>> = {
  'cut-entry': 'Ctrl+X', 'copy-entry': 'Ctrl+C', paste: 'Ctrl+V',
  rename: 'F2', delete: 'Delete', refresh: 'F5', create: 'Ctrl+Shift+N',
};

function menuButton(action: ContextAction, disabled = false, intoFolder = false) {
  const { icon } = actions[action];
  const label = intoFolder ? '粘贴到此文件夹' : actions[action].label;
  const shortcut = intoFolder ? undefined : shortcuts[action];
  const title = h(action === 'delete' ? '移入回收站' : label) + (shortcut ? ` (${shortcut})` : '');
  return `<button role="menuitem" type="button" data-file-action="${action}" title="${title}" ${disabled ? 'disabled' : ''}>
    ${svgIcon(icon)}<span>${h(label)}</span></button>`;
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
      if (!['ArrowDown', 'ArrowUp', 'ArrowLeft', 'ArrowRight'].includes(event.key)) return;
      const items = Array.from(this.element.querySelectorAll<HTMLButtonElement>('button:not(:disabled)'));
      if (!items.length) return;
      event.preventDefault();
      const current = items.indexOf(document.activeElement as HTMLButtonElement);
      const next = current < 0 ? 0 : (current + (event.key === 'ArrowDown' || event.key === 'ArrowRight' ? 1 : -1) + items.length) % items.length;
      items[next].focus();
    });
  }

  dismiss() {
    if (this.isOpen) this.element.hidePopover();
  }

  get isOpen() { return this.element.matches(':popover-open'); }

  open(event: MouseEvent, entries: FileEntry[], directory: boolean, canPaste: boolean, favorite: boolean, run: (action: ContextAction) => void) {
    this.dismiss();
    const groups: string[] = [];
    const addGroup = (actions: ContextAction[], quick = false) => {
      if (!actions.length) return;
      const buttons = actions.map(action => menuButton(action, action === 'paste' && !canPaste,
        action === 'paste' && entries.length === 1 && entries[0].directory));
      groups.push('<div role="group" class="' + (quick ? 'files-menu-quick' : 'files-menu-group') + '">' + buttons.join('') + '</div>');
    };
    if (!entries.length) {
      if (directory) addGroup(['create', 'create-file', 'paste']);
      addGroup(['refresh']);
    } else {
      const quick: ContextAction[] = ['cut-entry', 'copy-entry', 'rename'];
      if (supportsRecycle()) quick.push('delete');
      addGroup(quick, true);

      if (entries.length === 1) {
        const entry = entries[0];
        const open: ContextAction[] = entry.directory ? ['open', 'open-tab'] : [];
        if (!entry.directory && previewFormat(entry.name)) open.push('preview');
        addGroup([...open, 'system', 'editor']);
        const location: ContextAction[] = ['copy-path'];
        if (entry.directory) location.push(favorite ? 'unfavorite' : 'favorite');
        addGroup(location);
      }
      const archive: ContextAction[] = ['compress'];
      if (entries.every(entry => !entry.directory && /\.zip$/i.test(entry.name))) archive.push('extract');
      addGroup(archive);
      if (canPaste) addGroup(['paste']);
    }
    this.element.innerHTML = groups.join('');
    this.element.onclick = event => {
      const button = (event.target as Element).closest<HTMLButtonElement>('[data-file-action]');
      if (!button || button.disabled) return;
      this.dismiss();
      run(button.dataset.fileAction as ContextAction);
    };
    if (this.element.parentElement !== this.root) this.root.append(this.element);
    this.element.showPopover();
    this.element.scrollTop = 0;
    const anchor = (event.target as Element).getBoundingClientRect();
    const x = event.clientX || anchor.left;
    const y = event.clientY || anchor.bottom;
    this.element.style.left = `${Math.max(6, Math.min(x, innerWidth - this.element.offsetWidth - 6))}px`;
    this.element.style.top = `${Math.max(6, Math.min(y, innerHeight - this.element.offsetHeight - 6))}px`;
    (this.element.querySelector<HTMLButtonElement>('button:not(:disabled)') ?? this.element).focus({ preventScroll: true });
  }
}
