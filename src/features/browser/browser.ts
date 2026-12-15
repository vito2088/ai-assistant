import { listen } from '@tauri-apps/api/event';
import { getLocale, t } from '../../shared/i18n';
import { tabList, WorkspaceTabs } from '../../shared/workspace-tabs';
import { addressTarget } from './address';
import { browserAction, closeTab, location, navigate, type BrowserAction, type BrowserEvent } from './browser-api';
import { BrowserBookmarks } from './bookmarks';
import { BrowserHistory } from './history';
import { BrowserSurface } from './browser-surface';
import { browserView } from './browser-view';
import './browser.css';

type Tab = {
  url: string;
  title: string;
  draft: string | null;
  pendingUrl: string;
  error: string;
  loading: boolean;
  opened: boolean;
  operation?: Promise<void>;
};

export class BrowserWorkspace {
  private root = document.createElement('div');
  private tabs = new WorkspaceTabs<Tab>();
  private locale = '';
  private surface: BrowserSurface;
  private bookmarks: BrowserBookmarks;
  private history: BrowserHistory;
  private eventReady: Promise<unknown> | undefined;
  private locationTimer: number | undefined;

  constructor(private readonly notify: (message: string) => void) {
    this.root.className = 'workspace-tabbed';
    this.surface = new BrowserSurface(error => this.notify(t('浏览器操作失败：{0}', [error])));
    const openUrl = (url: string) => {
      const tab = this.tabs.active;
      const id = this.tabs.activeId;
      if (tab && id !== null && this.root.isConnected) this.browse(id, tab, url);
    };
    this.bookmarks = new BrowserBookmarks(notify, openUrl);
    this.history = new BrowserHistory(openUrl, notify);
    this.root.addEventListener('click', event => this.click(event));
    this.root.addEventListener('submit', event => {
      event.preventDefault();
      const tab = this.tabs.active;
      const id = this.tabs.activeId;
      if (!tab || id === null) return;
      this.history.dismiss();
      try {
        const input = this.address.value.trim();
        const url = addressTarget(input);
        if (url) this.browse(id, tab, url, input);
      } catch (error) {
        tab.error = t('无法在应用内打开此地址');
        this.update();
      }
    });
    this.root.addEventListener('input', event => {
      const tab = this.tabs.active;
      if (tab && event.target === this.address) tab.draft = this.address.value;
    });
  }

  private get address() { return this.root.querySelector<HTMLInputElement>('#browser-address')!; }

  mount(host: HTMLElement | null) {
    if (!host) {
      this.bookmarks.close();
      this.history.close();
      this.surface.show(null, null);
      window.clearInterval(this.locationTimer);
      this.locationTimer = undefined;
      return;
    }
    if (getLocale() !== this.locale) {
      this.locale = getLocale();
      this.history.close();
      this.root.innerHTML = browserView();
      this.history.mount(this.root);
    }
    if (this.root.parentElement !== host) host.replaceChildren(this.root);
    this.bookmarks.mount(this.root);
    if (!this.tabs.active) this.add();
    this.locationTimer ??= window.setInterval(() => void this.syncLocation(), 1000);
    this.update();
  }

  private add(url?: string) {
    const id = this.tabs.add(() => ({ url: '', title: '', draft: null, pendingUrl: '', error: '', loading: false, opened: false }));
    this.update();
    if (url) this.browse(id, this.tabs.active!, url);
    else this.address.focus();
  }

  private click(event: MouseEvent) {
    const button = (event.target as Element).closest<HTMLButtonElement>('button');
    if (!button) return;
    const active = this.tabs.active;
    if (button.dataset.bookmarks === 'save' && active?.opened && active.url && !active.loading && !active.pendingUrl) {
      this.bookmarks.open({ url: active.url, title: active.title });
      return;
    }
    if (button.dataset.bookmarks === 'open') {
      this.bookmarks.open();
      return;
    }
    if (button.dataset.tabAction) this.history.dismiss();
    const id = Number(button.dataset.tabId);
    switch (button.dataset.tabAction) {
      case 'add': this.add(); return;
      case 'select': this.tabs.select(id); this.update(); return;
      case 'close': {
        const tab = this.tabs.items.get(id);
        if (!tab) return;
        this.tabs.close(id);
        if (!this.tabs.active) this.add();
        else this.update();
        if (tab.opened || tab.operation) {
          void Promise.resolve(tab.operation).finally(() => closeTab(id))
            .catch(error => this.notify(t('浏览器操作失败：{0}', [error])));
        }
        return;
      }
    }
    if (button.dataset.browser) this.runAction(this.tabs.activeId, button.dataset.browser as BrowserAction);
  }

  private runAction(id: number | null, action: BrowserAction) {
    if (id === null) return;
    const tab = this.tabs.items.get(id);
    if (!tab?.opened) return;
    if (action === 'reload') {
      tab.error = '';
      tab.loading = true;
      this.update();
    }
    void browserAction(id, action).catch(error => {
      if (!this.tabs.items.has(id)) return;
      if (action === 'reload') {
        tab.loading = false;
        this.update();
      }
      this.notify(t('浏览器操作失败：{0}', [error]));
    });
  }

  private browse(id: number, tab: Tab, url: string, typed = '') {
    this.history.dismiss();
    tab.draft = null;
    tab.pendingUrl = url;
    tab.error = '';
    tab.loading = true;
    this.update();
    const operation = Promise.resolve(tab.operation).then(async () => {
      if (!this.tabs.items.has(id)) return;
      try {
        this.eventReady ??= listen<BrowserEvent>('browser-tab-update', ({ payload }) => this.readEvent(payload))
          .catch(error => { this.eventReady = undefined; throw error; });
        await this.eventReady;
        if (this.tabs.items.get(id) !== tab) return;
        await navigate(id, url);
        tab.opened = true;
        if (typed) this.history.visit(url, '', typed);
      } catch (error) {
        if (tab.operation === operation) {
          tab.loading = false;
          tab.draft ??= url;
          tab.pendingUrl = '';
          tab.error = t('浏览器操作失败：{0}', [t(String(error))]);
        }
      } finally {
        if (tab.operation === operation) tab.operation = undefined;
        if (this.tabs.items.get(id) === tab) this.update();
      }
    });
    tab.operation = operation;
  }

  private readEvent(event: BrowserEvent) {
    const tab = this.tabs.items.get(event.id);
    if (!tab) return;
    if (event.popup) {
      if (event.url && event.id === this.tabs.activeId && this.root.isConnected) this.add(event.url);
      return;
    }
    if (event.url && event.url !== tab.url) {
      if (event.loading) tab.title = '';
      tab.url = event.url;
    }
    if (event.url) tab.pendingUrl = '';
    if (event.title !== null) {
      tab.title = event.title;
      if (!tab.loading) this.history.updateTitle(tab.url, tab.title);
    }
    if (event.loading !== null) {
      tab.loading = event.loading;
      if (event.loading) tab.error = '';
      else if (event.url) this.history.visit(event.url, tab.title);
    }
    this.update();
  }

  private async syncLocation() {
    const id = this.tabs.activeId;
    const tab = this.tabs.active;
    if (id === null || !tab?.opened || tab.loading || document.hidden) return;
    const before = tab.url;
    const url = await location(id).catch(() => null);
    if (url && tab.url === before && url !== before && !tab.loading && this.tabs.active === tab) {
      tab.url = url;
      this.history.visit(url, tab.title);
      this.update();
    }
  }

  private update() {
    if (!this.root.isConnected) return;
    tabList(this.root.querySelector('.browser-tabs')!, this.tabs, {
      label: t('标签页'), add: t('新建标签页'), icon: 'globe',
      describe: tab => ({ name: tab.title || (tab.url && new URL(tab.url).hostname) || t('新标签页'), detail: tab.url }),
    });
    const tab = this.tabs.active;
    const value = tab?.draft ?? (tab?.pendingUrl || tab?.url || '');
    if (this.address.value !== value) this.address.value = value;
    this.root.querySelectorAll<HTMLButtonElement>('[data-browser]').forEach(button => { button.disabled = !tab?.opened; });
    this.root.querySelector<HTMLButtonElement>('[data-bookmarks="save"]')!.disabled = !tab?.opened || !tab.url || tab.loading || !!tab.pendingUrl;
    const status = this.root.querySelector<HTMLElement>('.browser-status')!;
    status.textContent = tab?.error || '';
    status.hidden = !status.textContent;
    this.updateProgress(tab);
    this.root.querySelector<HTMLElement>('.browser-empty')!.hidden = !!tab?.opened || !!tab?.loading;
    this.surface.show(this.root.querySelector('.browser-viewport'), tab?.opened ? this.tabs.activeId : null);
  }

  private updateProgress(tab?: Tab) {
    const bar = this.root.querySelector<HTMLElement>('.browser-progress')!;
    const id = String(this.tabs.activeId);
    const loading = !!tab?.loading;
    bar.setAttribute('aria-hidden', String(!loading));
    if (bar.dataset.tab !== id || tab?.error) {
      bar.dataset.tab = id;
      delete bar.dataset.phase;
    }
    if (loading && bar.dataset.phase !== 'loading') {
      // Reset the transition when switching tabs or reloading during the fade.
      delete bar.dataset.phase;
      void bar.offsetWidth;
      bar.dataset.phase = 'loading';
    } else if (!loading && bar.dataset.phase === 'loading') {
      bar.dataset.phase = 'done';
    }
  }
}
