import { pickOpen } from './file-picker';
import { addressTarget, COMPUTER, defaultFileSort, DirectoryNavigation, pathSegments, type DirectoryTarget, type FileSort } from './directory-navigation';
import { escapeHtml as esc, getLocale, h, t } from '../../shared/i18n';
import { createFile, createFolder, openPath, renameEntry, type FileEntry, type FileLocations } from './file-api';
import { FileMenu } from './file-menu';
import { directoryKey, type FolderFavorites } from './folder-favorites';
import { supportsRecycle, type FileOperations } from './file-operations';
import { FileSelection } from './file-selection';
import { batchRename } from './batch-rename';
import { breadcrumbs, directoryRows, fileManagerView, fileSize } from './file-view';
import { locationOptions, volumesView } from './volume-view';
import './file-manager.css';


type Visit = { target: DirectoryTarget; filter: string; scrollTop: number; openedPath?: string };

export class FolderView {
  private root = document.createElement('section');
  private menu = new FileMenu(this.root);
  private selection?: FileSelection;
  private showChecks = false;
  private readonly navigation: DirectoryNavigation;
  private locale = '';
  private filter = '';
  private sort = defaultFileSort;
  private back: Visit[] = [];
  private forward: Visit[] = [];
  private address = '';
  private initialized = false;

  private scrollTop = 0;
  private pendingReveal?: string;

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
        this.scrollTop = 0;
        this.renderEntries();
      }
    });
    this.root.addEventListener('submit', event => {
      if (!(event.target as HTMLElement).matches('.files-address')) return;
      event.preventDefault();
      if (this.root.querySelector<HTMLInputElement>('[name="address"]')!.hidden) return;
      const target = addressTarget(this.address);
      if (target) void this.go(target);
    });
    this.root.addEventListener('change', event => {
      const select = event.target as HTMLSelectElement;
      if (select.matches('.files-drive-select')) void this.go(select.value || COMPUTER);
    });
    this.root.addEventListener('dblclick', event => {
      if (event.ctrlKey || event.shiftKey || (event.target as Element).closest('input, button')) return;
      const row = (event.target as Element).closest<HTMLElement>('tr[data-file-index]');
      const entry = this.catalog?.entries[Number(row?.dataset.fileIndex)];
      if (entry) this.openEntry(entry);
    });
    this.root.addEventListener('click', event => {
      const target = event.target as Element;
      if (target.closest('[data-files="more"]')) return this.openMenu(event);
      if (target.matches('.files-crumbs, .files-path, .files-trail')) return this.editAddress(true);
      const header = (event.target as Element).closest<HTMLButtonElement>('[data-files-sort]');
      const column = header?.dataset.filesSort;
      if (column === 'name' || column === 'size' || column === 'type' || column === 'modified') {
        this.sortBy(column);
        return;
      }
      const button = (event.target as Element).closest<HTMLButtonElement>('[data-files]');
      if (button) void this.act(button).catch(error => this.notify(t('文件操作失败：{0}', [error])));
    });
    this.root.addEventListener('contextmenu', event => this.openMenu(event));
    this.root.addEventListener('keydown', event => {
      if (this.menu.isOpen || event.isComposing) return;
      const key = event.key.toLowerCase();
      if (event.ctrlKey && key === 'l') {
        event.preventDefault();
        this.editAddress(true);
        return;
      }
      if (event.ctrlKey && key === 'f') {
        event.preventDefault();
        this.root.querySelector<HTMLInputElement>('[name="filter"]')!.select();
        return;
      }
      if (key === 'escape' && (event.target as Element).matches('[name="address"]')) {
        this.address = this.catalog?.path ?? '';
        this.editAddress(false);
        this.root.querySelector<HTMLElement>('.files-list')!.focus();
        return;
      }
      if (key === 'f5' || (event.altKey && ['arrowleft', 'arrowright', 'arrowup'].includes(key))) {
        event.preventDefault();
        const action = key === 'f5' ? 'refresh' : key === 'arrowup' ? 'up' : key === 'arrowleft' ? 'back' : 'forward';
        this.root.querySelector<HTMLButtonElement>(`[data-files="${action}"]`)!.click();
        return;
      }
      if (event.ctrlKey && event.shiftKey && key === 'n' && this.catalog) {
        event.preventDefault();
        this.editName(this.catalog.path);
        return;
      }
      const target = event.target as Element;
      if (target.closest('input:not([type=checkbox]),textarea,select,[contenteditable=true]')) return;
      if (key === 'escape') this.operations.cancelCut();
      if (this.navigation.loading) return;
      const directory = this.catalog?.path;
      if ((event.ctrlKey || event.metaKey) && key === 'v' && directory && this.operations.canPaste) {
        event.preventDefault();
        void this.operations.run('paste', directory);
        return;
      }
      if (!target.closest('.files-list')) return;
      const entries = this.selection?.items ?? [];
      if (!directory) return;
      if (key === 'enter' && entries.length === 1 && !(event.target as Element).closest('button')) {
        event.preventDefault();
        this.openEntry(entries[0]);
      } else if (key === 'f2' && entries.length) {
        event.preventDefault();
        void this.renameSelected(directory, entries);
      } else if ((event.ctrlKey || event.metaKey) && entries.length && (key === 'c' || key === 'x')) {
        event.preventDefault();
        void this.operations.run(key === 'c' ? 'copy-entry' : 'cut-entry', directory, entries);
      } else if (key === 'delete' && entries.length && supportsRecycle()) {
        event.preventDefault();
        void this.operations.run('delete', directory, entries);
      }
    });
  }

  private openEntry(entry: FileEntry) {
    if (entry.directory) void this.go(entry.path);
    else void openPath(entry.path).catch(error => this.notify(t('文件操作失败：{0}', [t(String(error))])));
  }

  private async copyPath(entry: { path: string }) {
    await navigator.clipboard.writeText(entry.path);
    this.notify(t('已复制路径'));
  }

  private openMenu(event: MouseEvent) {
    const directory = this.catalog;
    const target = event.target as Element;
    const list = target.closest<HTMLElement>('.files-list');
    if (!list || (!directory && !this.navigation.onComputer)) return;
    event.preventDefault();
    if (this.navigation.loading || this.selection?.dragging) return;
    // An earlier scroll can still have a queued event when the menu opens.
    this.scrollTop = list.scrollTop;
    const index = Number(target.closest<HTMLElement>('[data-file-index]')?.dataset.fileIndex);
    const entry = directory?.entries[index];
    if (entry && !this.selection?.has(entry)) this.selection?.select(entry);
    const entries = entry ? this.selection?.items ?? [entry] : [];
    this.menu.open(event, entries, !!directory, this.operations.canPaste, !!entry?.directory && this.favorites.has(entry.path), action => {
      if (action === 'paste' && directory) {
        void this.operations.run('paste', entries.length === 1 && entry?.directory ? entry.path : directory.path);
        return;
      }
      if (action === 'favorite' || action === 'unfavorite') {
        if (entry?.directory) this.toggleFavorite(entry.path);
        return;
      }
      if (action === 'refresh') {
        void this.go(directory?.path ?? COMPUTER, true);
        return;
      }
      if (!directory) return;
      if (action === 'open' || action === 'open-tab' || action === 'copy-path') {
        if (!entry) return;
        if (action === 'open') this.openEntry(entry);
        if (action === 'open-tab') this.openInTab(entry.path);
        if (action === 'copy-path') void this.copyPath(entry).catch(error => this.notify(t('文件操作失败：{0}', [error])));
        return;
      }
      if (action === 'create-file' || action === 'create') {
        this.editName(directory.path, undefined, action === 'create' ? 'folder' : 'file');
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
  }

  private editAddress(edit: boolean) {
    const input = this.root.querySelector<HTMLInputElement>('[name="address"]')!;
    this.root.querySelector<HTMLElement>('.files-crumbs')!.hidden = edit;
    this.root.querySelector<HTMLElement>('[data-files="edit-address"]')!.hidden = edit;
    this.root.querySelector<HTMLElement>('.files-path [type="submit"]')!.hidden = !edit;
    input.hidden = !edit;
    input.value = this.address;
    if (edit) input.select();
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
        if (list.scrollTop === this.scrollTop) return;
        this.menu.dismiss();
        if (list.isConnected) this.scrollTop = list.scrollTop;
      });
      this.update();
    }
    if (this.root.parentElement !== host) {
      host.replaceChildren(this.root);
      this.root.querySelector<HTMLElement>('.files-list')!.scrollTop = this.scrollTop;
    }
    this.revealReturnedFolder();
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
      button.title = this.operations.pasteLabel + ' (Ctrl+V)';
      button.setAttribute('aria-label', this.operations.pasteLabel);
      button.classList.toggle('loading-state', this.operations.busy);
    }
    this.updateCutRows();
  }

  private updateCutRows() {
    const cut = this.operations.cutPaths;
    this.root.querySelectorAll<HTMLElement>('tr[data-file-index]').forEach(row => {
      const entry = this.catalog?.entries[Number(row.dataset.fileIndex)];
      row.classList.toggle('files-cut', !!entry && cut.has(entry.path));
    });
  }

  refreshDirectory(matches: (path: string) => boolean, names?: string[]) {
    const path = this.catalog?.path;
    if (path && !this.navigation.loading && matches(path)) {
      void this.go(path, true).then(opened => {
        if (opened && names?.length && this.catalog?.path === path) this.selection?.revealMany(names);
      });
    }
  }

  private async initialize() {
    const start = this.start;
    const revision = this.navigation.revision;
    const opened = await this.go(start ?? COMPUTER);
    if (!opened && this.preferred && start && this.navigation.revision === revision + 1) await this.go(COMPUTER);
  }

  private async go(target: DirectoryTarget, reload = false, direction?: 'back' | 'forward') {
    const current = this.catalog?.path ?? (this.navigation.onComputer ? COMPUTER : undefined);
    const list = this.root.querySelector<HTMLElement>('.files-list')!;
    const previous = {
      filter: this.filter,
      scrollTop: list.isConnected ? list.scrollTop : this.scrollTop,
      // Keep the path clicked in the listing even if opening a link resolves to another directory.
      openedPath: typeof target === 'string' ? target : undefined,
    };
    const opened = await this.navigation.open(target, reload);
    if (opened) {
      this.address = this.catalog?.path ?? '';
      this.editAddress(false);
      if (!reload) {
        const restored = direction ? this[direction].pop() : undefined;
        if (current !== undefined && current !== (this.catalog?.path ?? COMPUTER)) {
          const stack = direction === 'back' ? this.forward : this.back;
          stack.push({ ...previous, target: current });
          if (stack.length > 100) stack.shift();
          if (!direction) this.forward = [];
        }
        this.filter = restored?.filter ?? '';
        this.scrollTop = restored?.scrollTop ?? 0;
        this.selection?.clear();
        this.pendingReveal = restored?.openedPath ?? (typeof current === 'string' ? current : undefined);
      }
      this.onLocation();
      this.update();
      this.revealReturnedFolder();
    }
    return opened;
  }

  private revealReturnedFolder() {
    if (!this.pendingReveal || !this.root.isConnected) return;
    const path = this.pendingReveal;
    this.pendingReveal = undefined;
    if (!this.catalog) return;
    // A breadcrumb can jump several levels. Reveal the direct child of the visible directory.
    const segments = pathSegments(path);
    const parent = directoryKey(this.catalog.path);
    const index = segments.findIndex(segment => directoryKey(segment.path) === parent);
    if (index < 0 || index + 1 === segments.length) return;
    const child = directoryKey(segments[index + 1].path);
    const folder = this.catalog.entries.find(entry => entry.directory && directoryKey(entry.path) === child);
    if (folder && this.selection?.reveal(folder.name)) {
      this.scrollTop = this.root.querySelector<HTMLElement>('.files-list')!.scrollTop;
    }
  }

  private update() {
    const directory = this.catalog;
    const onComputer = this.navigation.onComputer || (this.navigation.revision <= 1 && this.start === null && !this.catalog);
    const status = this.root.querySelector<HTMLElement>('.files-status')!;
    status.classList.toggle('loading-state', this.navigation.loading);
    status.textContent = this.navigation.status;
    status.hidden = !this.navigation.status;
    const address = this.root.querySelector<HTMLInputElement>('[name="address"]')!;
    address.value = this.address;
    address.placeholder = t(onComputer ? '此电脑' : '输入绝对路径');
    this.root.querySelector<HTMLInputElement>('[name="filter"]')!.value = this.filter;
    const crumbs = this.root.querySelector<HTMLElement>('.files-crumbs')!;
    crumbs.innerHTML = `<div class="files-trail">${breadcrumbs(directory?.path ?? '')}</div>`;
    crumbs.scrollLeft = 0;
    const copyAddress = this.root.querySelector<HTMLButtonElement>('[data-files="copy-address"]')!;
    copyAddress.hidden = !directory;
    copyAddress.disabled = this.navigation.loading;
    this.root.querySelector<HTMLButtonElement>('[data-files="back"]')!.disabled = !this.back.length;
    this.root.querySelector<HTMLButtonElement>('[data-files="forward"]')!.disabled = !this.forward.length;
    this.root.querySelector<HTMLButtonElement>('[data-files="up"]')!.disabled = !directory;
    this.root.querySelector<HTMLElement>('.files-commands')!.hidden = !directory;
    this.root.querySelector<HTMLElement>('.files-summary')!.hidden = !directory;
    for (const action of ['create', 'create-file', 'system']) {
      const button = this.root.querySelector<HTMLButtonElement>(`[data-files="${action}"]`)!;
      button.hidden = !directory;
      button.disabled = this.navigation.loading;
    }
    this.favorites.renderToggle(this.root, directory?.path);
    this.updateDriveSelect(directory?.path);
    this.updatePaste();
    if (this.navigation.loading) {
      this.menu.dismiss();
      this.updateSelection();
    } else this.renderEntries();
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
    this.updateCutRows();
    this.selection?.render();
  }

  private sortBy(column: FileSort['column']) {
    this.sort = { column, direction: this.sort.column === column && this.sort.direction === 'ascending' ? 'descending' : 'ascending' };
    this.scrollTop = 0;
    this.renderEntries();
    this.root.querySelector<HTMLButtonElement>(`[data-files-sort="${column}"]`)?.focus({ preventScroll: true });
  }

  private updateSelection() {
    this.root.querySelector('[data-files="toggle-selection"]')!.setAttribute('aria-pressed', String(this.showChecks));
    this.root.querySelector('.files-list')!.classList.toggle('show-selection', this.showChecks);
    const selected = this.selection?.items ?? [];
    const count = selected.length;
    for (const action of ['copy-entry', 'cut-entry', 'rename-selection', 'delete']) {
      const button = this.root.querySelector<HTMLButtonElement>(`[data-files="${action}"]`)!;
      button.disabled = !count || this.navigation.loading;
      button.hidden = action === 'delete' && !supportsRecycle();
    }
    const total = this.catalog?.entries.length ?? 0;
    const visible = this.root.querySelectorAll('tr[data-file-index]').length;
    const info = [visible === total ? t('共 {0} 项', [total]) : t('{0} / {1} 个项目', [visible, total])];
    if (count) {
      info.push(t('已选 {0} 项', [count]));
      if (selected.every(item => !item.directory && item.size !== null)) {
        info.push(fileSize(selected.reduce((sum, item) => sum + item.size!, 0), new Intl.NumberFormat(getLocale(), { maximumFractionDigits: 1 })));
      }
    }
    this.root.querySelector<HTMLElement>('.files-summary span')!.textContent = info.join('  ·  ');
    this.root.querySelector<HTMLButtonElement>('[data-files="clear-selection"]')!.hidden = !count;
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
      case 'copy-address': if (directory && !this.navigation.loading) await this.copyPath(directory); break;
      case 'edit-address': this.editAddress(true); break;
      case 'crumb': if (button.dataset.path) await this.go(button.dataset.path); break;
      case 'back':
      case 'forward': {
        const visit = this[button.dataset.files].at(-1);
        if (visit) await this.go(visit.target, false, button.dataset.files);
        break;
      }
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
      case 'create-file': if (directory) this.editName(directory.path, undefined, 'file'); break;
      case 'create': if (directory) this.editName(directory.path); break;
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
        if (this.catalog?.path === directory && !this.navigation.loading && await this.go(directory, true)) {
          if (!this.selection?.reveal(name) && this.filter) {
            this.filter = '';
            this.root.querySelector<HTMLInputElement>('[name="filter"]')!.value = '';
            this.renderEntries();
            this.selection?.reveal(name);
          }
        }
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
    const dot = entry?.name.lastIndexOf('.') ?? -1;
    if (entry && !entry.directory && dot > 0) input.setSelectionRange(0, dot);
    else input.select();
  }
}
