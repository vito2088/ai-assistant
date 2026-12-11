import { invoke } from '@tauri-apps/api/core';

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

export const listDirectory = (path: string | null) => invoke<Directory>('files_list', { path });
export const createFolder = (directory: string, name: string) => invoke('files_create_folder', { directory, name });
export const renameEntry = (directory: string, oldName: string, name: string) => invoke('files_rename', { directory, oldName, name });
export const openPath = (path: string) => invoke('files_open', { path });
