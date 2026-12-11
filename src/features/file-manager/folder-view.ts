import { open } from '@tauri-apps/plugin-dialog';
import { escapeHtml as esc, getLocale, h, t } from '../../shared/i18n';
import { createFolder, listDirectory, openPath, renameEntry, type Directory, type FileEntry } from './file-api';
import { directoryRows, fileManagerView } from './file-view';
import './file-manager.css';

export class FolderView {
  private root = document.createElement('section');
  private catalog: Directory | null = null;
  private locale = '';
  private filter = '';
  private address = '';
  private status = '';
  private loading = false;
  private request = 0;
  private initialized = false;

  private scrollTop = 0;

  constructor(
    private readonly start: string | null,
    private readonly notify: (message: string) => void,
    private readonly onLocation: () => void,
    private readonly openInTab: (path: string) => void,
  ) {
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
      if (this.address.trim()) void this.go(this.address);
    });
    this.root.addEventListener('click', event => {
      const button = (event.target as Element).closest<HTMLButtonElement>('[data-files]');
      if (button) void this.act(button).catch(error => this.notify(t('文件操作失败：{0}', [error])));
    });
  }

  get location() { return this.catalog?.path ?? this.start; }

  mount(host: HTMLElement) {
    if (getLocale() !== this.locale) {
      this.locale = getLocale();
      this.root.innerHTML = fileManagerView();
      const list = this.root.querySelector<HTMLElement>('.files-list')!;
      list.addEventListener('scroll', () => { if (list.isConnected) this.scrollTop = list.scrollTop; });
      this.update();
    }
    if (this.root.parentElement !== host) {
      host.replaceChildren(this.root);
      this.root.querySelector<HTMLElement>('.files-list')!.scrollTop = this.scrollTop;
    }
    if (!this.initialized) {
      this.initialized = true;
      void this.go(this.start);
    }
  }

  private async go(path: string | null, reload = false) {
    const request = ++this.request;
    this.loading = true;
    this.status = t('正在读取文件夹…');
    this.update();
    try {
      const catalog = await listDirectory(path);
      if (request !== this.request) return;
      this.catalog = catalog;
      this.address = catalog.path;
      if (!reload) { this.filter = ''; this.scrollTop = 0; }
      this.status = '';
      this.onLocation();
    } catch (error) {
      if (request === this.request) this.status = t('无法读取文件夹：{0}', [t(String(error))]);
    } finally {
      if (request === this.request) {
        this.loading = false;
        this.update();
      }
    }
  }

  private update() {
    const status = this.root.querySelector<HTMLElement>('.files-status')!;
    status.textContent = this.status;
    status.hidden = !this.status;
    this.root.querySelector<HTMLInputElement>('[name="address"]')!.value = this.address;
    this.root.querySelector<HTMLInputElement>('[name="filter"]')!.value = this.filter;
    this.root.querySelector<HTMLButtonElement>('[data-files="up"]')!.disabled = !this.catalog?.parent;
    for (const action of ['create', 'system']) {
      this.root.querySelector<HTMLButtonElement>(`[data-files="${action}"]`)!.disabled = !this.catalog || this.loading;
    }
    this.renderEntries();
  }

  private renderEntries() {
    const list = this.root.querySelector<HTMLElement>('.files-list')!;
    list.innerHTML = this.catalog ? directoryRows(this.catalog.entries, this.filter) : '';
    list.scrollTop = this.scrollTop;
  }

  private async act(button: HTMLButtonElement) {
    const directory = this.catalog;
    const entry = directory?.entries[Number(button.closest<HTMLElement>('[data-file-index]')?.dataset.fileIndex)];
    switch (button.dataset.files) {
      case 'home': await this.go(null); break;
      case 'up': if (directory?.parent) await this.go(directory.parent); break;
      case 'refresh': await this.go(directory?.path ?? null, true); break;
      case 'choose': {
        const picked = await open({ directory: true, multiple: false, defaultPath: directory?.path });
        if (typeof picked === 'string') await this.go(picked);
        break;
      }
      case 'system': if (directory) await openPath(directory.path); break;
      case 'open':
        if (entry?.directory) await this.go(entry.path);
        else if (entry) await openPath(entry.path);
        break;
      case 'open-tab': if (entry?.directory) this.openInTab(entry.path); break;
      case 'copy':
        if (entry) {
          await navigator.clipboard.writeText(entry.path);
          this.notify(t('已复制路径'));
        }
        break;
      case 'create': if (directory) this.editName(directory.path); break;
      case 'rename': if (directory && entry) this.editName(directory.path, entry); break;
    }
  }

  private editName(directory: string, entry?: FileEntry) {
    const title = entry ? '重命名' : '新建文件夹';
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
        else await createFolder(directory, name);
        dialog.close();
        if (this.catalog?.path === directory && !this.loading) await this.go(directory, true);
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
