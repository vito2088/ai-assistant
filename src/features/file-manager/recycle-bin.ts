import { escapeHtml as esc, getLocale, h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import { emptyRecycleBin, listRecycleBin, openRecycleBin, restoreRecycledItem, type RecycledItem } from './file-api';
import { fileSize } from './file-view';

export class RecycleBinView {
  private root = document.createElement('section');
  private items: RecycledItem[] = [];
  private filter = '';
  private busy = false;
  private locale = '';
  private error = '';

  constructor(
    private readonly notify: (message: string) => void,
    private readonly refreshDirectory: (directory: string) => void,
  ) {
    this.root.className = 'files-page files-recycle';
    this.root.addEventListener('input', event => {
      this.filter = (event.target as HTMLInputElement).value;
      this.draw();
    });
    this.root.addEventListener('click', event => {
      const button = (event.target as Element).closest<HTMLButtonElement>('[data-bin]');
      if (!button || button.disabled) return;
      const action = button.dataset.bin;
      if (action === 'system') {
        void openRecycleBin().catch(error => this.notify(t('文件操作失败：{0}', [t(String(error))])));
      }
      if (action === 'restore') {
        const item = this.items.find(row => row.id === button.dataset.id);
        if (item?.id) void this.refresh(item);
      }
      if (action === 'refresh' || action === 'empty') void this.refresh(action);
    });
  }

  mount(host: HTMLElement) {
    if (this.locale !== getLocale()) {
      this.locale = getLocale();
      this.root.innerHTML = `<div class="files-heading"><h1>${h('回收站')}</h1>
        <button type="button" data-bin="system">${svgIcon('expand')}${h('打开系统回收站')}</button>
      </div>
      <div class="files-toolbar">
        <input type="search" aria-label="${h('按名称筛选')}" placeholder="${h('按名称筛选')}">
        <button type="button" data-bin="refresh">${svgIcon('refresh')}${h('刷新')}</button>
        <button type="button" data-bin="empty">${svgIcon('trash')}${h('清空回收站')}</button>
      </div>
      <p class="files-status" role="status"></p>
      <div class="files-list scroll-area"></div>`;
      this.root.querySelector('input')!.value = this.filter;
      this.draw();
    }
    if (this.root.parentElement !== host) {
      host.replaceChildren(this.root);
      void this.refresh();
    }
  }

  private async refresh(action: 'refresh' | 'empty' | RecycledItem = 'refresh') {
    if (this.busy || (action === 'empty' && (!this.items.length || this.filter.trim()))) return;
    this.busy = true;
    this.error = '';
    this.draw();
    try {
      let restored: RecycledItem | undefined;
      try {
        if (action === 'empty') await emptyRecycleBin();
        else if (action !== 'refresh' && action.id) {
          await restoreRecycledItem(action.id);
          restored = action;
        }
      } catch (error) {
        this.notify(t(String(error)));
      }
      // A cancelled Windows conflict dialog can also return success. Check the actual list.
      this.items = await listRecycleBin();
      if (restored && !this.items.some(item => item.id === restored.id)) {
        if (restored.originalLocation) this.refreshDirectory(restored.originalLocation);
        this.notify(t('已还原“{0}”', [restored.name]));
      }
    } catch (error) {
      this.items = [];
      this.error = t('无法读取回收站：{0}', [t(String(error))]);
    } finally {
      this.busy = false;
      this.draw();
    }
  }

  private draw() {
    const query = this.filter.trim().toLocaleLowerCase(this.locale);
    const status = this.root.querySelector<HTMLElement>('.files-status')!;
    const list = this.root.querySelector<HTMLElement>('.files-list')!;
    this.root.querySelector<HTMLButtonElement>('[data-bin="refresh"]')!.disabled = this.busy;
    this.root.querySelector<HTMLButtonElement>('[data-bin="empty"]')!.disabled = this.busy || !this.items.length || !!query;
    status.classList.toggle('loading-state', this.busy && !this.error);
    if (this.busy || this.error) {
      status.textContent = this.error || t('正在更新回收站…');
      list.replaceChildren();
      return;
    }
    const rows = query ? this.items.filter(item => item.name.toLocaleLowerCase(this.locale).includes(query)) : this.items;
    status.textContent = query ? t('显示 {0} / {1} 项。取消筛选后可清空回收站。', [rows.length, this.items.length])
      : this.items.length ? t('共 {0} 项。清空将永久删除所有驱动器回收站中的项目。', [this.items.length]) : '';
    if (!rows.length) {
      list.innerHTML = `<p class="files-empty">${h(this.items.length ? '没有符合筛选条件的文件' : '回收站为空')}</p>`;
      return;
    }
    const dates = new Intl.DateTimeFormat(this.locale, { dateStyle: 'short', timeStyle: 'short' });
    const sizes = new Intl.NumberFormat(this.locale, { maximumFractionDigits: 1 });
    list.innerHTML = `<table><thead><tr><th scope="col">${h('名称')}</th><th scope="col">${h('原位置')}</th>
      <th scope="col" class="bin-date">${h('删除时间')}</th><th scope="col" class="bin-size">${h('大小')}</th>
      <th scope="col" class="bin-action">${h('操作')}</th></tr></thead>
      <tbody>${rows.map(item => {
        const name = esc(item.name);
        const location = esc(item.originalLocation || '–');
        const restoreLabel = item.id ? h('还原“{0}”', [item.name]) : h('请在系统回收站中还原该项目');
        return `<tr><td title="${name}"><span class="bin-name">${svgIcon(item.directory ? 'folder' : 'file')}<span>${name}</span></span></td>
          <td title="${location}">${location}</td><td>${item.deletedAt === null ? '–' : dates.format(item.deletedAt)}</td>
          <td>${fileSize(item.size, sizes)}</td>
          <td class="bin-action"><button type="button" data-bin="restore" data-id="${esc(item.id || '')}"
            title="${restoreLabel}" aria-label="${restoreLabel}" ${item.id ? '' : 'disabled'}>${h('还原')}</button></td></tr>`;
      }).join('')}</tbody></table>`;
  }
}
