import { getLocale } from '../../shared/i18n';
import { Channel, invoke } from '@tauri-apps/api/core';

export type FileEntry = {
  name: string;
  path: string;
  directory: boolean;
  size: number | null;
  modified: number | null;
};

export type Directory = {
  path: string;
  parent: string | null;
  entries: FileEntry[];
};

export type Volume = {
  path: string;
  label: string | null;
  space: { available: number; total: number } | null;
  kind: 'local' | 'removable' | 'network' | 'optical' | 'other' | 'filesystem';
};

export type FileLocations = { volumes: Volume[]; downloads: string | null };
export type RecycledItem = {
  id: string | null;
  name: string;
  directory: boolean;
  originalLocation: string | null;
  deletedAt: number | null;
  size: number | null;
};

export const listLocations = () => invoke<FileLocations>('files_locations');
export const listRecycleBin = () => invoke<RecycledItem[]>('files_recycle_bin');
export const restoreRecycledItem = (id: string) => invoke<void>('files_restore_recycled_item', { id });
export const emptyRecycleBin = () => invoke<void>('files_empty_recycle_bin');
export const openRecycleBin = () => invoke<void>('disk_cleanup_open_system', { page: 'recycleBin' });
export const listDirectory = (path: string | null) => invoke<Directory>('files_list', { path });
export const createFolder = (directory: string, name: string) => invoke('files_create_folder', { directory, name });
export const createFile = (directory: string, name: string) => invoke('files_create_file', { directory, name });
export const renameEntry = (directory: string, oldName: string, name: string) => invoke('files_rename', { directory, oldName, name });
export const openPath = (path: string) => invoke('files_open', { path });
export const readPreviewData = (path: string, text: boolean) => invoke<ArrayBuffer>('files_preview_data', { path, text });
export const readWorkbookPreview = (path: string, sheet: number) => invoke<{
  sheets: string[]; rows: string[][]; firstRow: number; firstColumn: number; truncated: boolean;
}>('files_preview_workbook', { path, sheet });
export const readDocumentPreview = (path: string) => invoke<{ text: string; truncated: boolean }>('files_preview_document', { path });
export type PickedPath = { path: string; directory: boolean; parent: string | null };
export const validateSelection = (path: string) => invoke<PickedPath>('files_validate_selection', { path });
export const validateSave = (directory: string, name: string) =>
  invoke<{ path: string; exists: boolean }>('files_validate_save', { directory, name });
type FileVersion = { directory: boolean; size: number; modified: number | null; stamp: string };
export type PasteConflict = { relative: string; incoming: FileVersion; existing: FileVersion };
export type PastePlan = { conflicts: PasteConflict[]; merges: number; error: string | null };
export type PasteDecision = { conflict: PasteConflict; choice: 'both' | 'skip' | 'replace' };
type PasteResult = { name: string | null; written: number; skipped: number; copies: number; replaced: number };

export const previewPaste = (sources: string[], directory: string) =>
  invoke<PastePlan[]>('files_paste_preview', { sources, directory });

export const pasteEntry = (source: string, directory: string, cut: boolean, decisions: PasteDecision[]) =>
  invoke<PasteResult>('files_paste', { source, directory, cut, decisions, locale: getLocale() });
export type ArchiveProgress = { bytes: number; totalBytes: number; entries: number; totalEntries: number; current: string };
export function archiveEntry(path: string, extract: boolean, onProgress: (value: ArchiveProgress) => void) {
  const progress = new Channel<ArchiveProgress>();
  progress.onmessage = onProgress;
  return invoke('files_archive', { path, extract, progress });
}
export const recycleEntry = (path: string) => invoke('files_recycle', { path });
