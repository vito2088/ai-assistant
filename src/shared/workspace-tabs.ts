import { escapeHtml as esc, h } from './i18n';
import { svgIcon } from './icons';
import './workspace-tabs.css';

export class WorkspaceTabs<T> {
  private nextId = 0;
  readonly items = new Map<number, T>();
  activeId: number | null = null;

  add(create: (id: number) => T) {
    const id = ++this.nextId;
    this.items.set(id, create(id));
    this.activeId = id;
    return id;
  }

  select(id: number) {
    if (this.items.has(id)) this.activeId = id;
  }

  close(id: number) {
    const ids = [...this.items.keys()];
    this.items.delete(id);
    if (this.activeId === id) {
      const index = ids.indexOf(id);
      this.activeId = ids[index + 1] ?? ids[index - 1] ?? null;
    }
  }

  get active() {
    return this.activeId === null ? undefined : this.items.get(this.activeId);
  }
}

export function tabList<T>(nav: HTMLElement, tabs: WorkspaceTabs<T>, options: {
  label: string;
  add?: string;
  icon: 'folder' | 'globe' | 'file';
  describe: (item: T) => { name: string; detail?: string; status?: string };
}) {
  const scrollTop = nav.querySelector<HTMLElement>('.workspace-tab-list')?.scrollTop ?? 0;
  const focused = (document.activeElement as HTMLElement | null)?.closest<HTMLButtonElement>('[data-tab-action]');
  const focusSelector = focused && nav.contains(focused)
    ? `[data-tab-action="${focused.dataset.tabAction}"]${focused.dataset.tabId ? `[data-tab-id="${focused.dataset.tabId}"]` : ''}`
    : null;
  nav.setAttribute('aria-label', options.label);
  nav.innerHTML = `<div class="workspace-tabs-heading"><strong>${esc(options.label)}</strong>${options.add ? `<button type="button" data-tab-action="add" title="${esc(options.add)}" aria-label="${esc(options.add)}">${svgIcon('add')}</button>` : ''}</div>
  <div class="workspace-tab-list">${[...tabs.items].map(([id, item]) => {
    const { name, detail, status } = options.describe(item);
    return `<div class="workspace-tab-item ${id === tabs.activeId ? 'selected' : ''}">
      <button type="button" class="workspace-tab-select" data-tab-action="select" data-tab-id="${id}" title="${esc(detail || name)}" aria-current="${id === tabs.activeId}">
        ${svgIcon(options.icon)}<span>${esc(name)}</span>${status ? `<i class="workspace-tab-status" title="${esc(status)}" role="img" aria-label="${esc(status)}"></i>` : ''}
      </button>
      <button type="button" class="workspace-tab-close" data-tab-action="close" data-tab-id="${id}" title="${h('关闭{0}', [name])}" aria-label="${h('关闭{0}', [name])}">${svgIcon('close')}</button>
    </div>`;
  }).join('')}</div>`;
  nav.querySelector<HTMLElement>('.workspace-tab-list')!.scrollTop = scrollTop;
  if (focusSelector) (nav.querySelector<HTMLButtonElement>(focusSelector)
    ?? nav.querySelector<HTMLButtonElement>('[aria-current="true"]'))?.focus({ preventScroll: true });
}
