import { invoke } from '@tauri-apps/api/core';

export type BrowserAction = 'back' | 'forward' | 'reload';
type BrowserRect = { x: number; y: number; width: number; height: number };
export type BrowserBounds = BrowserRect & { overlay?: BrowserRect };

export type BrowserEvent = {
  id: number;
  url: string | null;
  title: string | null;
  loading: boolean | null;
  popup: boolean;
};

export type BookmarkFolder = { id: number; name: string };
export type Bookmark = { id: number; title: string; url: string; folderId: number | null };
export type BookmarkLibrary = { folders: BookmarkFolder[]; bookmarks: Bookmark[] };

export const navigate = (id: number, url: string) => invoke('browser_navigate', { id, url });
export const closeTab = (id: number) => invoke('browser_close', { id });
export const present = (id: number | null, bounds: BrowserBounds | null) => invoke('browser_present', { id, bounds });
export const location = (id: number) => invoke<string | null>('browser_location', { id });
export const browserAction = (id: number, action: BrowserAction) => invoke('browser_action', { id, action });
export const listBookmarks = () => invoke<BookmarkLibrary>('browser_bookmarks');
export const createBookmarkFolder = (name: string) => invoke<BookmarkFolder>('browser_create_bookmark_folder', { name });
export const saveBookmark = (url: string, title: string, folderId: number | null) =>
  invoke('browser_save_bookmark', { url, title, folderId });
