import { basename, dirname, isAbsolute, join } from '@tauri-apps/api/path';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open, save, type OpenDialogOptions, type SaveDialogOptions } from '@tauri-apps/plugin-dialog';
import { t } from '../../shared/i18n';
import { FilePickerDialog, type PickerRequest } from './file-picker-dialog';
import { defaultFileLocation } from './location-picker';

type Purpose = { purpose?: string };
type OpenOptions = OpenDialogOptions & Purpose;
type SaveOptions = SaveDialogOptions & Purpose;
let active = false;

const asList = (paths: string | string[] | null) => typeof paths === 'string' ? [paths] : paths;

async function choose(purpose: string, initial: string | undefined, request: Omit<PickerRequest, 'start'>) {
  if (active) return null;
  active = true;
  const key = `file_picker_directory:${purpose}`;
  try {
    let recent: string | null = null;
    try { recent = localStorage.getItem(key); } catch { /* Browsing still works without a saved location. */ }
    const initialPath = initial && await isAbsolute(initial) ? initial : null;
    const start = [...new Set([initialPath, recent, defaultFileLocation()].filter((path): path is string => !!path))];
    const result = await new FilePickerDialog({ ...request, start }).show();
    const first = result?.items[0];
    const directory = first?.directory ? first.path : first?.parent;
    if (directory) {
      try { localStorage.setItem(key, directory); } catch { /* Keep the result when storage is unavailable. */ }
    }
    return result;
  } finally {
    active = false;
  }
}

export function pickOpen(options: OpenOptions & { multiple: true }): Promise<string[] | null>;
export function pickOpen(options?: OpenOptions & { multiple?: false }): Promise<string | null>;
export async function pickOpen(options: OpenOptions = {}) {
  const { purpose = 'open', ...system } = options;
  if (getCurrentWindow().label !== 'main') return open(system);
  const result = await choose(purpose, system.defaultPath, {
    title: system.title ?? t(system.directory ? '选择文件夹' : '打开本地文件'),
    mode: system.directory ? 'folder' : 'file',
    multiple: system.multiple,
    filters: system.directory ? undefined : system.filters,
    native: async (directory, _filename, filter) =>
      asList(await open({ ...system, defaultPath: directory ?? system.defaultPath, filters: filter ? [filter] : system.filters })),
  });
  const paths = result?.items.map(item => item.path);
  return system.multiple ? paths ?? null : paths?.[0] ?? null;
}

export async function pickSave(options: SaveOptions = {}) {
  const { purpose = 'save', ...system } = options;
  // Capture overlays and pinned images use the native dialog over their own small windows.
  if (getCurrentWindow().label !== 'main') return save(system);
  const filename = system.defaultPath ? await basename(system.defaultPath) : '';
  const initial = system.defaultPath && await isAbsolute(system.defaultPath) ? await dirname(system.defaultPath) : undefined;
  const result = await choose(purpose, initial, {
    title: system.title ?? t('另存为'),
    mode: 'save',
    filename,
    filters: system.filters,
    native: async (directory, name, filter) => asList(await save({
      ...system,
      defaultPath: directory && name ? await join(directory, name) : directory ?? system.defaultPath,
      filters: filter ? [filter] : system.filters,
    })),
  });
  return result?.items[0]?.path ?? null;
}

export async function quickOpenLocal() {
  const title = t('打开本地文件');
  const result = await choose('quick-open', undefined, {
    title,
    mode: 'quick',
    native: async (directory, _filename, _filters, folders) =>
      asList(await open({ title, defaultPath: directory ?? undefined, directory: folders, multiple: false })),
  });
  return result && { item: result.items[0], action: result.action };
}
