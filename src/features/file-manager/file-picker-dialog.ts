import { basename, dirname } from '@tauri-apps/api/path';
import type { DialogFilter } from '@tauri-apps/plugin-dialog';
import { confirm } from '../../shared/app-dialog';
import { t } from '../../shared/i18n';
import { addressTarget, COMPUTER, DirectoryNavigation, type DirectoryTarget } from './directory-navigation';
import { validateSave, validateSelection, type FileEntry, type PickedPath } from './file-api';
import { pickerLayout, pickerPlaces, pickerRows, type PickerMode } from './file-picker-view';
import './file-picker.css';

export type OpenAction = 'accept' | 'editor' | 'system';
export type PickerChoice = { items: PickedPath[]; action: OpenAction };
export type PickerRequest = {
  title: string;
  mode: PickerMode;
  multiple?: boolean;
  filters?: DialogFilter[];
  filename?: string;
  start: string[];
  native: (directory: string | null, filename: string, filter: DialogFilter | undefined, folders: boolean) => Promise<string[] | null>;
};

export function matchesFilter(name: string, filter?: DialogFilter) {
  return !filter?.extensions.length || filter.extensions.some(extension => extension === '*' || name.toLowerCase().endsWith('.' + extension.toLowerCase()));
}

export function saveName(name: string, filter?: DialogFilter) {
  const extension = filter?.extensions[0];
  if (name.trim() && extension && extension !== '*' && !/\.[^.]+$/.test(name)) name += '.' + extension;
  if (!matchesFilter(name, filter)) throw new Error(t('所选文件类型不匹配'));
  return name;
}

export class FilePickerDialog {
  private dialog = document.createElement('dialog');
  private navigation = new DirectoryNavigation(opened => this.draw(opened));
  private selected = new Map<string, FileEntry>();
  private filterIndex = 0;
  private busy = false;
  private message = '';
  private done = false;
  private result: PickerChoice | null = null;

  constructor(private readonly request: PickerRequest) {
    this.dialog.className = 'file-picker';
    this.dialog.setAttribute('aria-labelledby', 'local-file-picker-title');
    this.dialog.innerHTML = pickerLayout(request.title, request.mode, request.filename ?? '', request.filters?.map(filter => filter.name) ?? []);
    this.dialog.addEventListener('click', event => this.click(event));
    this.dialog.addEventListener('input', event => {
      const input = event.target as HTMLInputElement;
      if (input.name === 'filter') this.drawList();
      if (input.name === 'filename') this.drawControls();
    });
    this.dialog.addEventListener('change', event => this.change(event));
    this.dialog.addEventListener('submit', event => {
      event.preventDefault();
      const target = addressTarget(this.input('address'));
      if (target && !this.busy) void this.goToAddress(target);
    });
    this.dialog.addEventListener('keydown', event => {
      if (event.key === 'Enter' && (event.target as HTMLElement).matches('input[name="filename"]')) {
        event.preventDefault();
        void this.accept('accept');
      }
    });
    this.dialog.addEventListener('cancel', event => { if (this.busy) event.preventDefault(); });
  }

  show() {
    const focus = document.activeElement;
    return new Promise<PickerChoice | null>(resolve => {
      this.dialog.addEventListener('close', () => {
        this.done = true;
        this.navigation.revision++;
        this.dialog.remove();
        if (focus instanceof HTMLElement && focus.isConnected) focus.focus({ preventScroll: true });
        resolve(this.result);
      }, { once: true });
      document.body.append(this.dialog);
      this.dialog.showModal();
      this.dialog.querySelector<HTMLInputElement>('[name="address"]')?.focus();
      void this.initialize();
    });
  }

  private async initialize() {
    let revision = this.navigation.revision;
    for (const path of this.request.start) {
      if (this.done || this.navigation.revision !== revision) return;
      const selected = await validateSelection(path).catch(() => null);
      if (this.done || this.navigation.revision !== revision) return;
      const directory = selected?.directory ? selected.path : selected?.parent;
      if (directory) {
        const opened = await this.navigate(directory);
        if (opened || this.navigation.revision !== revision + 1) return;
        revision = this.navigation.revision;
      }
    }
    if (!this.done && this.navigation.revision === revision) await this.navigate(COMPUTER);
  }

  private get filter() { return this.request.filters?.[this.filterIndex]; }
  private input(name: string) { return this.dialog.querySelector<HTMLInputElement>(`[name="${name}"]`)?.value ?? ''; }

  private navigate(target: DirectoryTarget, refresh = false) {
    this.message = '';
    return this.navigation.open(target, refresh);
  }

  private async goToAddress(target: string) {
    const revision = this.navigation.revision;
    const selected = await validateSelection(target).catch(() => null);
    if (this.done || this.navigation.revision !== revision) return;
    if (!selected || selected.directory) { await this.navigate(selected?.path ?? target); return; }
    const name = await basename(selected.path);
    if (this.done || this.navigation.revision !== revision) return;
    if (this.request.mode === 'folder' || !matchesFilter(name, this.filter)) {
      this.message = t('所选文件类型不匹配');
      this.drawControls();
      return;
    }
    if (!selected.parent || !await this.navigate(selected.parent)) return;
    if (this.request.mode === 'save') this.dialog.querySelector<HTMLInputElement>('[name="filename"]')!.value = name;
    else {
      const entry = this.navigation.directory?.entries.find(entry => entry.path === selected.path);
      if (entry && !this.selected.has(entry.path)) this.select(entry);
    }
    this.drawControls();
  }

  private draw(opened: boolean) {
    if (this.done) return;
    if (opened) {
      this.dialog.querySelector<HTMLInputElement>('[name="address"]')!.value = this.navigation.directory?.path ?? '';
      this.dialog.querySelector<HTMLInputElement>('[name="filter"]')!.value = '';
      if (!this.request.multiple) this.selected.clear();
    }
    this.dialog.querySelector('.picker-places')!.innerHTML = pickerPlaces(this.navigation);
    this.drawList();
  }

  private drawList() {
    this.dialog.querySelector('.picker-list')!.innerHTML = pickerRows(this.navigation, this.input('filter'), this.request.mode, !!this.request.multiple, name => matchesFilter(name, this.filter));
    this.drawControls();
  }

  private drawControls() {
    const { mode } = this.request;
    const { directory, loading, status } = this.navigation;
    const blocked = this.busy || loading;
    const complete = mode === 'save' ? !!directory && !!this.input('filename').trim()
      : mode === 'file' ? this.selected.size > 0 : !!directory || this.selected.size > 0;
    const setDisabled = (action: string, disabled: boolean) => {
      const button = this.dialog.querySelector<HTMLButtonElement>(`[data-picker="${action}"]`);
      if (button) button.disabled = disabled;
    };
    for (const action of ['accept', 'editor', 'system']) setDisabled(action, blocked || !complete);
    setDisabled('up', blocked || !directory);
    for (const action of ['native', 'native-folder']) setDisabled(action, this.busy);
    this.dialog.querySelectorAll<HTMLButtonElement>('[data-picker="cancel"]').forEach(button => { button.disabled = this.busy; });
    this.dialog.querySelector('.picker-count')!.textContent = this.selected.size ? t('已选 {0} 项', [this.selected.size]) : '';
    const accept = this.dialog.querySelector<HTMLButtonElement>('[data-picker="accept"]')!;
    if (mode === 'folder') accept.textContent = t(this.selected.size ? '确认选择' : '选择此文件夹');
    const hint = this.dialog.querySelector<HTMLElement>('.picker-status')!;
    hint.classList.toggle('loading-state', loading && !this.message);
    hint.textContent = this.message || status;
    hint.hidden = !hint.textContent;
    this.dialog.querySelectorAll<HTMLElement>('[data-row]').forEach(row => {
      const entry = directory?.entries[Number(row.dataset.row)];
      const selected = !!entry && this.selected.has(entry.path);
      row.classList.toggle('selected', selected);
      const checkbox = row.querySelector<HTMLInputElement>('input');
      if (checkbox) checkbox.checked = selected;
      if (entry && !entry.directory) row.querySelector('button')?.setAttribute('aria-pressed', String(selected));
    });
  }

  private change(event: Event) {
    const input = event.target as HTMLInputElement;
    if (this.busy) return;
    if (input.name === 'extension') {
      this.filterIndex = Number(input.value);
      for (const [path, entry] of this.selected) {
        if (!entry.directory && !matchesFilter(entry.name, this.filter)) this.selected.delete(path);
      }
      this.drawList();
    } else {
      const entry = this.navigation.directory?.entries[Number(input.dataset.pickCheck)];
      if (entry) this.select(entry);
    }
  }

  private click(event: MouseEvent) {
    const button = (event.target as Element).closest<HTMLButtonElement>('button');
    if (!button || this.busy) return;
    const { picker, place, pickEntry } = button.dataset;
    if (picker === 'cancel') this.dialog.close();
    else if (picker === 'native' || picker === 'native-folder') void this.accept('accept', picker);
    else if (picker === 'up') void this.navigate(this.navigation.directory?.parent ?? COMPUTER);
    else if (picker === 'refresh') void this.navigate(this.navigation.directory?.path ?? COMPUTER, true);
    else if (picker === 'accept' || picker === 'editor' || picker === 'system') void this.accept(picker);
    else if (place !== undefined) void this.navigate(place || COMPUTER);
    else if (pickEntry !== undefined && !this.navigation.loading) {
      const entry = this.navigation.directory?.entries[Number(pickEntry)];
      if (!entry) return;
      if (entry.directory) void this.navigate(entry.path);
      else if (this.request.mode === 'save') {
        this.dialog.querySelector<HTMLInputElement>('[name="filename"]')!.value = entry.name;
        this.drawControls();
      } else {
        this.select(entry);
        if (!this.request.multiple && event.detail === 2) void this.accept('accept');
      }
    }
  }

  private select(entry: FileEntry) {
    const selected = this.selected.has(entry.path);
    if (!this.request.multiple) this.selected.clear();
    if (this.request.multiple && selected) this.selected.delete(entry.path);
    else this.selected.set(entry.path, entry);
    this.message = '';
    this.drawControls();
  }

  private async accept(action: OpenAction, native?: 'native' | 'native-folder') {
    if (this.busy || (this.navigation.loading && !native)) return;
    this.busy = true;
    this.message = '';
    this.drawControls();
    try {
      const { mode } = this.request;
      const directory = this.navigation.directory?.path ?? null;
      if (mode === 'save') {
        const filename = this.input('filename');
        const picked = native ? (await this.request.native(directory, filename, this.filter, false))?.[0] : undefined;
        if ((native && !picked) || (!directory && !picked)) return;
        const original = picked ? await basename(picked) : filename;
        const name = saveName(original, this.filter);
        const parent = picked ? await dirname(picked) : directory!;
        const target = await validateSave(parent, name);
        if (target.exists && (!native || name !== original)
          && !await confirm(t('已存在同名文件，是否覆盖 {0}？', [name]), { kind: 'warning', focusCancel: true })) return;
        this.result = { items: [{ path: target.path, parent, directory: false }], action };
      } else {
        const folders = mode === 'folder' || native === 'native-folder';
        const paths = native ? await this.request.native(directory, '', this.filter, folders)
          : this.selected.size ? [...this.selected.keys()] : mode !== 'file' && directory ? [directory] : null;
        if (!paths?.length) return;
        if (!folders && (await Promise.all(paths.map(path => basename(path)))).some(name => !matchesFilter(name, this.filter))) throw new Error(t('所选文件类型不匹配'));
        const items = await Promise.all(paths.map(validateSelection));
        if (mode !== 'quick' && items.some(item => item.directory !== folders)) throw new Error(t('所选文件类型不匹配'));
        this.result = { items: [...new Map(items.map(item => [item.path, item])).values()], action };
      }
      this.dialog.close();
    } catch (error) {
      this.message = t('文件操作失败：{0}', [error instanceof Error ? error.message : t(String(error))]);
    } finally {
      this.busy = false;
      if (this.dialog.open) this.drawControls();
    }
  }
}
