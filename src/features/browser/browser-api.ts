import { invoke } from '@tauri-apps/api/core';

export type BrowserAction = 'back' | 'forward' | 'reload';
export type BrowserBounds = { x: number; y: number; width: number; height: number };

export type BrowserEvent = {
  id: number;
  url: string | null;
  title: string | null;
  loading: boolean | null;
  popup: boolean;
};

export const navigate = (id: number, url: string) => invoke('browser_navigate', { id, url });
export const closeTab = (id: number) => invoke('browser_close', { id });
export const present = (id: number | null, bounds: BrowserBounds | null) => invoke('browser_present', { id, bounds });
export const location = (id: number) => invoke<string | null>('browser_location', { id });
export const browserAction = (id: number, action: BrowserAction) => invoke('browser_action', { id, action });
