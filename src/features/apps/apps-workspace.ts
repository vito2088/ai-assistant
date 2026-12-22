import { svgIcon } from '../../shared/icons';
import { Channel, invoke } from '@tauri-apps/api/core';
import { confirm } from '../../shared/app-dialog';
import { escapeHtml as esc, h, t } from '../../shared/i18n';
import './apps-workspace.css';

type SystemApp = {
  id: string; name: string; publisher: string; version: string; canOpen: boolean;
  uninstall: 'registered' | 'settings' | 'protected';
};

export class AppsWorkspace {
  private section: 'built-in' | 'system' = 'built-in';
  private filter = '';
  private items?: SystemApp[];
  private loading = false;
  private icons = new Map<string, string>();
  private generation = 0;
  private error = '';
  private acting = new Set<string>();
  private windows = navigator.userAgent.includes('Windows');

  constructor(private readonly update: () => void, private readonly notify: (message: string) => void) {}

  view(builtIn: string, home: boolean) {
    if (!home) return builtIn;
    return `<div class="apps-workspace">
      <nav class="apps-navigation" aria-label="${h('应用')}">
        <div class="apps-sections">
        <button type="button" data-action="apps-built-in" aria-pressed="${this.section === 'built-in'}">${h('内置应用')}</button>
        <button type="button" data-action="apps-system" aria-pressed="${this.section === 'system'}">${h('系统应用')}</button>
        </div>
        <label class="search-field">${svgIcon('search')}<input type="search" id="apps-search" value="${esc(this.filter)}" placeholder="${h('搜索应用')}" aria-label="${h('搜索应用')}"></label>
      </nav>
      ${this.section === 'built-in' ? `<div class="apps-built-in">${builtIn}<p class="apps-no-built-in" hidden>${h('没有符合条件的应用')}</p></div>`
        : `<div class="apps-system">
          <div class="apps-system-toolbar">${this.loading ? `<span class="loading-state" role="status">${h('正在读取系统应用…')}</span>` : ''}${this.windows ? `<button type="button" data-action="apps-refresh" ${this.loading ? 'disabled' : ''}>${h('刷新')}</button><button type="button" data-action="apps-settings">${h('管理 Windows 应用')}</button>` : ''}</div>
          <div class="apps-system-list scroll-area">${this.systemRows()}</div>
        </div>`}
    </div>`;
  }

  filterBy(value: string) {
    this.filter = value;
    if (this.section === 'built-in') this.updateBuiltIn();
    else {
      const list = document.querySelector('.apps-system-list');
      if (list) list.innerHTML = this.systemRows();
    }
  }

  updateBuiltIn() {
    const host = document.querySelector('.apps-built-in');
    if (!host) return;
    const search = this.filter.trim().toLocaleLowerCase();
    let visible = 0;
    host.querySelectorAll<HTMLButtonElement>('.tool-launcher').forEach(button => {
      button.hidden = !button.textContent?.toLocaleLowerCase().includes(search);
      if (!button.hidden) visible++;
    });
    host.querySelector<HTMLElement>('.apps-no-built-in')!.hidden = visible !== 0;
  }

  async select(section: 'built-in' | 'system') {
    this.section = section;
    this.filter = '';
    if (section === 'system' && this.windows && !this.items && !this.loading) await this.refresh();
    else this.update();
  }

  async refresh() {
    if (!this.windows || this.loading) return;
    this.loading = true;
    this.error = '';
    this.update();
    const generation = ++this.generation;
    const icons = new Channel<[string, string][]>();
    icons.onmessage = batch => {
      if (generation !== this.generation) return;
      for (const [id, png] of batch) {
        if (!/^[A-Za-z0-9+/]+=*$/.test(png)) continue;
        this.icons.set(id, png);
        const node = document.querySelector<HTMLElement>(`[data-system-icon="${CSS.escape(id)}"]`);
        if (node) node.innerHTML = this.iconContent(id, '');
      }
    };
    try {
      this.items = await invoke<SystemApp[]>('system_apps_list', { icons });
      const ids = new Set(this.items.map(item => item.id));
      for (const id of this.icons.keys()) if (!ids.has(id)) this.icons.delete(id);
    }
    catch (error) { this.error = t('无法读取系统应用：{0}', [String(error)]); }
    finally { this.loading = false; this.update(); }
  }

  async action(action: 'open' | 'uninstall' | 'settings', id = '') {
    const item = this.items?.find(app => app.id === id);
    if (action === 'open' && !item?.canOpen) return;
    if (action === 'uninstall' && item?.uninstall !== 'registered') return;
    const key = action + ':' + id;
    if (this.acting.has(key)) return;
    this.acting.add(key);
    try {
      if (action === 'uninstall' && !await confirm(t('启动 {0} 的卸载程序？', [item!.name]), { destructive: true, focusCancel: true })) return;
      await invoke('system_apps_action', { id, action });
      if (action === 'uninstall') this.notify(t('已启动卸载程序'));
    } finally { this.acting.delete(key); }
  }

  private iconContent(id: string, name: string) {
    const png = this.icons.get(id);
    return png ? `<img src="data:image/png;base64,${png}" alt="" loading="lazy">` : esc(Array.from(name.trim())[0] ?? '•');
  }

  private systemRows() {
    if (!this.windows) return `<p>${h('系统应用管理仅支持 Windows')}</p>`;
    if (this.loading && !this.items) return `<div class="apps-skeleton" aria-hidden="true">${'<div><i></i><span></span><b></b></div>'.repeat(7)}</div>`;
    const warning = this.error ? `<p role="alert">${esc(this.error)}</p>` : '';
    if (!this.items) return warning;
    const filter = this.filter.trim().toLocaleLowerCase();
    const visible = (this.items ?? []).filter(item => `${item.name} ${item.publisher} ${item.version}`.toLocaleLowerCase().includes(filter));
    return warning + (visible.map(item => `<article class="app-system-row">
      <span class="app-system-icon" aria-hidden="true" data-system-icon="${esc(item.id)}">${this.iconContent(item.id, item.name)}</span>
      <div class="app-system-info"><strong>${esc(item.name)}</strong><small>${esc([item.publisher, item.version].filter(Boolean).join(' · '))}</small></div>
      <div class="app-system-actions">
        ${item.canOpen ? `<button type="button" data-action="apps-launch" data-app-id="${esc(item.id)}">${h('打开')}</button>` : ''}
        ${item.uninstall === 'registered' ? `<button type="button" data-action="apps-uninstall" data-app-id="${esc(item.id)}">${h('卸载')}</button>`
          : item.uninstall === 'settings' ? `<button type="button" data-action="apps-settings">${h('在系统设置管理')}</button>`
            : `<small>${h('受保护')}</small>`}
      </div></article>`).join('') || `<p>${h('没有符合条件的应用')}</p>`);
  }
}
