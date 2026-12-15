import { pickOpen } from './file-picker';
import { addressTarget, COMPUTER, defaultFileSort, DirectoryNavigation, type DirectoryTarget, type FileSort } from './directory-navigation';
import { escapeHtml as esc, getLocale, h, t } from '../../shared/i18n';
import { createFile, createFolder, openPath, renameEntry, type FileEntry, type FileLocations } from './file-api';
import { FileMenu } from './file-menu';
import type { FolderFavorites } from './folder-favorites';
import { supportsRecycle, type FileOperations } from './file-operations';
import { FileSelection } from './file-selection';
import { batchRename } from './batch-rename';
import { directoryRows, fileManagerView } from './file-view';
import { locationOptions, volumesView } from './volume-view';
import './file-manager.css';


export class FolderView {
  private root = document.createElement('section');
  private menu = new FileMenu(this.root);
  private selection?: FileSelection;
  private readonly navigation: DirectoryNavigation;
  private locale = '';
  private filter = '';
  private sort = defaultFileSort;
  private showChecks = false;
  private address = '';
  private initialized = false;

  private scrollTop = 0;

  constructor(
    private readonly start: string | null,
    private readonly preferred: boolean,
    private readonly loadLocations: (refresh?: boolean) => Promise<FileLocations>,
    private readonly operations: FileOperations,
    private readonly notify: (message: string) => void,
    private readonly onLocation: () => void,
    private readonly openInTab: (path: string) => void,
    private readonly openInEditor: (path: string) => Promise<void>,
    private readonly favorites: FolderFavorites,
  ) {
    this.navigation = new DirectoryNavigation(opened => { if (!opened) this.update(); }, this.loadLocations);
    this.root.className = 'files-page';
    this.root.addEventListener('input', event => {
      const input = event.target as HTMLInputElement;
      if (input.name === 'address') this.address = input.value;
      if (input.name === 'filter') {
        this.filter = input.value;
        this.renderEntries();
      }
    });
    this.root.addEventListener('submit', event => {
      if (!(event.target as HTMLElement).matches('.files-address')) return;
      event.preventDefault();
      const target = addressTarget(this.address);
      if (target) void this.go(target);
    });
    this.root.addEventListener('change', event => {
      const select = event.target as HTMLSelectElement;
      if (select.matches('.files-drive-select')) void this.go(select.value || COMPUTER);
    });
    this.root.addEventListener('click', event => {
      const header = (event.target as Element).closest<HTMLButtonElement>('[data-files-sort]');
      const column = header?.dataset.filesSort;
      if (column === 'name' || column === 'size' || column === 'modified') {
        this.sortBy(column);
        return;
      }
      const button = (event.target as Element).closest<HTMLButtonElement>('[data-files]');
      if (button) void this.act(button).catch(error => this.notify(t('文件操作失败：{0}', [error])));
    });
    this.root.addEventListener('contextmenu', event => {
      const directory = this.catalog;
      const target = event.target as Element;
      if (!target.closest('.files-list') || (!directory && !this.navigation.onComputer)) return;
      event.preventDefault();
      if (this.selection?.dragging) return;
      const index = Number(target.closest<HTMLElement>('[data-file-index]')?.dataset.fileIndex);
      const entry = directory?.entries[index];
      const entries = entry && this.selection?.has(entry) ? this.selection.items : entry ? [entry] : [];
      this.menu.open(event, entries, !!directory, this.operations.canPaste, !!entry?.directory && this.favorites.has(entry.path), action => {
        if (action === 'favorite' || action === 'unfavorite') {
          if (entry?.directory) this.toggleFavorite(entry.path);
          return;
        }
        if (action === 'refresh') {
          void this.go(directory?.path ?? COMPUTER, true);
          return;
        }
        if (!directory) return;
        if (action === 'create-file') {
          this.editName(directory.path, undefined, 'file');
          return;
        }
        if (action === 'preview') {
          if (entry) void import('./file-preview').then(module => module.showFilePreview(entry))
            .catch(error => this.notify(t('文件操作失败：{0}', [t(String(error))])));
          return;
        }
        const task = action === 'editor' && entry ? this.openInEditor(entry.path)
          : action === 'system' && entry ? openPath(entry.path)
          : action === 'rename' ? this.renameSelected(directory.path, entries)
          : action !== 'editor' && action !== 'system' ? this.operations.run(action, directory.path, entries)
          : undefined;
        void task?.catch(error => this.notify(t('文件操作失败：{0}', [t(String(error))])));
      });
    });
    this.root.addEventListener('keydown', event => {
      if (!(event.target as Element).closest('.files-list') || this.menu.isOpen) return;
      const directory = this.catalog?.path;
      const entries = this.selection?.items ?? [];
      if (!directory) return;
      const key = event.key.toLowerCase();
      if (key === 'f2' && entries.length) {
        event.preventDefault();
        void this.renameSelected(directory, entries);
      } else if ((event.ctrlKey || event.metaKey) && key === 'v' && this.operations.canPaste) {
        event.preventDefault();
        void this.operations.run('paste', directory);
      } else if ((event.ctrlKey || event.metaKey) && entries.length && (key === 'c' || key === 'x')) {
        event.preventDefault();
        void this.operations.run(key === 'c' ? 'copy-entry' : 'cut-entry', directory, entries);
      } else if (key === 'delete' && entries.length && supportsRecycle()) {
        event.preventDefault();
        void this.operations.run('delete', directory, entries);
      }
    });
  }

  get location() { return this.navigation.onComputer ? null : this.catalog?.path ?? this.start; }
  private get catalog() { return this.navigation.directory; }

  mount(host: HTMLElement) {
    if (getLocale() !== this.locale) {
      this.locale = getLocale();
      this.root.innerHTML = fileManagerView();
      const list = this.root.querySelector<HTMLElement>('.files-list')!;
      this.selection = new FileSelection(list, () => this.catalog?.entries ?? [], () => this.updateSelection());
      list.addEventListener('scroll', () => {
        this.menu.dismiss();
        if (list.isConnected) this.scrollTop = list.scrollTop;
      });
      this.update();
    }
    if (this.root.parentElement !== host) {
      host.replaceChildren(this.root);
      this.root.querySelector<HTMLElement>('.files-list')!.scrollTop = this.scrollTop;
    }
    this.updatePaste();
    this.favorites.renderToggle(this.root, this.catalog?.path);
    if (!this.initialized) {
      this.initialized = true;
      void this.initialize();
    }
  }

  openFavorite(path: string) {
    void this.go(path);
  }

  private toggleFavorite(path: string) {
    this.favorites.toggle(path);
    this.favorites.renderToggle(this.root, this.catalog?.path);
    this.onLocation();
  }

  updatePaste() {
    const button = this.root.querySelector<HTMLButtonElement>('[data-files="paste"]');
    if (button) {
      button.hidden = !this.catalog;
      button.disabled = !this.operations.canPaste || this.navigation.loading;
    }
  }

  refreshDirectory(matches: (path: string) => boolean) {
    const path = this.catalog?.path;
    if (path && !this.navigation.loading && matches(path)) void this.go(path, true);
  }

  private async initialize() {
    const start = this.start;
    const revision = this.navigation.revision;
    const opened = await this.go(start ?? COMPUTER);
    if (!opened && this.preferred && start && this.navigation.revision === revision + 1) await this.go(COMPUTER);
  }

  private async go(target: DirectoryTarget, reload = false) {
    const opened = await this.navigation.open(target, reload);
    if (opened) {
      this.address = this.catalog?.path ?? '';
      if (!reload) { this.filter = ''; this.scrollTop = 0; this.selection?.clear(); }
      this.onLocation();
      this.update();
    }
    return opened;
  }

  private update() {
    const directory = this.catalog;
    const onComputer = this.navigation.onComputer || (this.navigation.revision <= 1 && this.start === null && !this.catalog);
    const status = this.root.querySelector<HTMLElement>('.files-status')!;
    status.textContent = this.navigation.status;
    status.hidden = !this.navigation.status;
    const address = this.root.querySelector<HTMLInputElement>('[name="address"]')!;
    address.value = this.address;
    address.placeholder = t(onComputer ? '此电脑' : '输入绝对路径');
    this.root.querySelector<HTMLInputElement>('[name="filter"]')!.value = this.filter;
    this.root.querySelector<HTMLElement>('.files-heading h1')!.textContent = t(onComputer ? '此电脑' : '文件管理');
    this.root.querySelector('[data-files="computer"]')!.setAttribute('aria-pressed', String(onComputer));
    this.root.querySelector<HTMLButtonElement>('[data-files="up"]')!.disabled = !directory;
    for (const action of ['create', 'system', 'toggle-selection']) {
      const button = this.root.querySelector<HTMLButtonElement>(`[data-files="${action}"]`)!;
      button.hidden = !directory;
      button.disabled = this.navigation.loading;
    }
    this.favorites.renderToggle(this.root, directory?.path);
    this.updateDriveSelect(directory?.path);
    this.updatePaste();
    this.renderEntries();
  }

  private updateDriveSelect(path?: string) {
    const select = this.root.querySelector<HTMLSelectElement>('.files-drive-select')!;
    const volume = path && this.navigation.locations?.volumes.find(volume => path.toLowerCase().startsWith(volume.path.toLowerCase()));
    select.innerHTML = (path && !volume ? `<option value="current" disabled>${h('当前位置')}</option>` : '')
      + locationOptions(this.navigation.locations).map(choice => `<option value="${esc(choice.path)}">${esc(choice.label)}</option>`).join('');
    select.value = volume ? volume.path : path ? 'current' : '';
  }

  private renderEntries() {
    this.menu.dismiss();
    const list = this.root.querySelector<HTMLElement>('.files-list')!;
    list.innerHTML = this.navigation.onComputer ? volumesView(this.navigation.locations?.volumes ?? [], this.filter)
      : this.catalog ? directoryRows(this.catalog.entries, this.filter, this.sort) : '';
    list.scrollTop = this.scrollTop;
    this.selection?.render();
  }

  private sortBy(column: FileSort['column']) {
    this.sort = { column, direction: this.sort.column === column && this.sort.direction === 'ascending' ? 'descending' : 'ascending' };
    this.scrollTop = 0;
    this.renderEntries();
    this.root.querySelector<HTMLButtonElement>(`[data-files-sort="${column}"]`)?.focus({ preventScroll: true });
  }

  private updateSelection() {
    this.root.querySelector('.files-directory')?.classList.toggle('show-selection', this.showChecks);
    this.root.querySelector('[data-files="toggle-selection"]')?.setAttribute('aria-pressed', String(this.showChecks));
    const controls = this.root.querySelector<HTMLElement>('.files-selection-controls');
    if (!controls) return;
    const count = this.selection?.items.length ?? 0;
    controls.hidden = !count;
    controls.querySelector('span')!.textContent = t('已选 {0} 项', [count]);
    controls.querySelector<HTMLButtonElement>('[data-files="delete"]')!.hidden = !supportsRecycle();
  }

  private async renameSelected(directory: string, entries: FileEntry[]) {
    if (entries.length === 1) this.editName(directory, entries[0]);
    else if (entries.length > 1) {
      const changes = await batchRename(entries);
      if (changes?.length) await this.operations.rename(directory, changes);
    }
  }

  private async act(button: HTMLButtonElement) {
    const directory = this.catalog;
    const index = Number(button.closest<HTMLElement>('[data-file-index]')?.dataset.fileIndex);
    const entry = directory?.entries[index];
    const volume = this.navigation.onComputer ? this.navigation.locations?.volumes[index] : undefined;
    const folderPath = volume?.path ?? (entry?.directory ? entry.path : undefined);
    switch (button.dataset.files) {
      case 'favorite': if (directory) this.toggleFavorite(directory.path); break;
      case 'computer': await this.go(COMPUTER, this.navigation.onComputer); break;
      case 'home': await this.go(null); break;
      case 'up': if (directory) await this.go(directory.parent ?? COMPUTER); break;
      case 'refresh': await this.go(this.location ?? COMPUTER, true); break;
      case 'choose': {
        const picked = await pickOpen({ directory: true, defaultPath: directory?.path, purpose: 'file-manager' });
        if (typeof picked === 'string') await this.go(picked);
        break;
      }
      case 'system': if (directory) await openPath(directory.path); break;
      case 'open':
        if (folderPath) await this.go(folderPath);
        else if (entry) await openPath(entry.path);
        break;
      case 'open-tab': if (folderPath) this.openInTab(folderPath); break;
      case 'copy-entry':
      case 'cut-entry':
      case 'paste':
      case 'delete':
        if (directory) await this.operations.run(button.dataset.files, directory.path, entry ? [entry] : this.selection?.items);
        break;
      case 'rename-selection': if (directory) await this.renameSelected(directory.path, this.selection?.items ?? []); break;
      case 'clear-selection': this.selection?.clear(); break;
      case 'toggle-selection':
        this.showChecks = !this.showChecks;
        this.updateSelection();
        break;
      case 'copy-path':
        if (entry) {
          await navigator.clipboard.writeText(entry.path);
          this.notify(t('已复制路径'));
        }
        break;
      case 'create': if (directory) this.editName(directory.path); break;
      case 'rename': if (directory && entry) this.editName(directory.path, entry); break;
    }
  }

  private editName(directory: string, entry?: FileEntry, kind: 'file' | 'folder' = 'folder') {
    const title = entry ? '重命名' : kind === 'file' ? '新建文件' : '新建文件夹';
    const dialog = document.createElement('dialog');
    dialog.className = 'files-name-dialog';
    dialog.setAttribute('aria-labelledby', 'files-name-title');
    dialog.innerHTML = `<form><h2 id="files-name-title">${h(title)}</h2>
      <label>${h('名称')}<input name="filename" value="${esc(entry?.name ?? '')}" required autofocus></label>
      <p class="files-name-error" role="alert"></p>
      <div><button type="button">${h('取消')}</button><button type="submit" class="primary">${h('保存')}</button></div>
    </form>`;
    const form = dialog.querySelector('form')!;
    const input = form.elements.namedItem('filename') as HTMLInputElement;
    const buttons = Array.from(form.querySelectorAll('button'));
    let saving = false;
    buttons[0].addEventListener('click', () => dialog.close());
    dialog.addEventListener('cancel', event => { if (saving) event.preventDefault(); });
    dialog.addEventListener('close', () => dialog.remove(), { once: true });
    form.addEventListener('submit', async event => {
      event.preventDefault();
      if (saving) return;
      saving = true;
      const name = input.value;
      for (const control of [...buttons, input]) control.disabled = true;
      try {
        if (entry) await renameEntry(directory, entry.name, name);
        else if (kind === 'file') await createFile(directory, name);
        else await createFolder(directory, name);
        dialog.close();
        if (this.catalog?.path === directory && !this.navigation.loading) await this.go(directory, true);
      } catch (error) {
        dialog.querySelector<HTMLElement>('.files-name-error')!.textContent = t(String(error));
      } finally {
        saving = false;
        for (const control of [...buttons, input]) control.disabled = false;
        if (dialog.open) input.focus();
      }
    });
    document.body.append(dialog);
    dialog.showModal();
    input.select();
  }
}
