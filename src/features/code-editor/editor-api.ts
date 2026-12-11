import { invoke } from '@tauri-apps/api/core';

export type ProjectEntry = { name: string; path: string; directory: boolean };
export type Project = { root: string; name: string; entries: ProjectEntry[] };
export type FileContents = { text: string; version: string; bom: boolean; ending: 'Lf' | 'Crlf' | 'Cr' };

export const openFolder = (path: string) => invoke<Project>('code_editor_open_folder', { path });
export const readFolder = (root: string, path: string) => invoke<ProjectEntry[]>('code_editor_list', { root, path });
export const readDocument = (root: string, path: string) => invoke<FileContents>('code_editor_read', { root, path });
export const createDocument = (root: string, path: string) => invoke<string>('code_editor_create', { root, path });
export const saveDocument = (root: string, path: string, text: string, file: FileContents) =>
  invoke<string>('code_editor_save', { root, path, text, version: file.version, ending: file.ending });
