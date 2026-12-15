import { escapeHtml as esc, t } from './i18n';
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

type PinnedTab = {
  action: string;
  name: string;
  icon: Parameters<typeof svgIcon>[0];
  title?: string;
  disabled?: boolean;
  id?: number;
};

export function tabList<T>(nav: HTMLElement, tabs: WorkspaceTabs<T>, options: {
  label: string;
  pinned?: PinnedTab[];
  add?: string;
  beforeAdd?: HTMLElement;
  icon: 'folder' | 'globe' | 'file';
  describe: (item: T) => { name: string; detail?: string; status?: string };
}) {
  const activeElement = document.activeElement as HTMLElement | null;
  const focusBeforeAdd = options.beforeAdd?.contains(activeElement);
  const focused = activeElement?.closest<HTMLButtonElement>('[data-tab-action]');
  const focusSelector = focused && nav.contains(focused)
    ? `[data-tab-action="${focused.dataset.tabAction}"]${focused.dataset.tabId ? `[data-tab-id="${focused.dataset.tabId}"]` : ''}`
    : null;
  nav.setAttribute('aria-label', options.label);
  const pinnedMarkup = options.pinned?.map(({ action, name, icon, title, disabled, id }) => {
    const current = id === tabs.activeId;
    return `<div class="workspace-tab-item ${current ? 'selected' : ''}">
      <button type="button" class="workspace-tab-select" data-tab-action="${esc(action)}" title="${esc(title || name)}" aria-current="${current}" ${disabled ? 'disabled' : ''}>
        ${svgIcon(icon)}<span>${esc(name)}</span>
      </button>
    </div>`;
  }).join('');

  let list = nav.querySelector<HTMLElement>('.workspace-tab-list');
  if (!list) {
    nav.innerHTML = '<div class="workspace-tabs-heading"><strong></strong></div><div class="workspace-tab-list"></div>';
    list = nav.querySelector<HTMLElement>('.workspace-tab-list')!;
  }
  const heading = nav.querySelector<HTMLElement>('.workspace-tabs-heading')!;
  const pinned = nav.querySelector<HTMLElement>('.workspace-tabs-pinned');
  if (pinnedMarkup) {
    const shortcuts = pinned ?? document.createElement('div');
    shortcuts.className = 'workspace-tabs-pinned';
    if (shortcuts.innerHTML !== pinnedMarkup) shortcuts.innerHTML = pinnedMarkup;
    if (!pinned) nav.prepend(shortcuts);
  } else pinned?.remove();

  heading.querySelector('strong')!.textContent = options.label;
  let add = heading.querySelector<HTMLButtonElement>('[data-tab-action="add"]');
  if (options.add) {
    if (!add) {
      add = document.createElement('button');
      add.type = 'button';
      add.dataset.tabAction = 'add';
      add.innerHTML = svgIcon('add');
      heading.append(add);
    }
    add.title = options.add;
    add.setAttribute('aria-label', options.add);
  } else {
    add?.remove();
    add = null;
  }
  if (options.beforeAdd && options.beforeAdd.parentElement !== heading) heading.insertBefore(options.beforeAdd, add);

  const rows = new Map(Array.from(list.children, node => {
    const row = node as HTMLElement;
    return [Number(row.dataset.workspaceTab), row] as const;
  }));
  const visible = [...tabs.items].filter(([id]) => !options.pinned?.some(tab => tab.id === id));
  const visibleIds = new Set(visible.map(([id]) => id));
  const scrollTop = list.scrollTop;
  for (const [id, row] of rows) if (!visibleIds.has(id)) row.remove();
  let nextRow = list.firstElementChild;
  for (const [id, item] of visible) {
    const { name, detail, status } = options.describe(item);
    let row = rows.get(id);
    if (!row) {
      row = document.createElement('div');
      row.className = 'workspace-tab-item';
      row.dataset.workspaceTab = String(id);
      row.innerHTML = `<button type="button" class="workspace-tab-select" data-tab-action="select" data-tab-id="${id}">${svgIcon(options.icon)}<span></span></button>
        <button type="button" class="workspace-tab-close" data-tab-action="close" data-tab-id="${id}">${svgIcon('close')}</button>`;
    }
    if (row !== nextRow) list.insertBefore(row, nextRow);
    nextRow = row.nextElementSibling;

    const selected = id === tabs.activeId;
    row.classList.toggle('selected', selected);
    const select = row.querySelector<HTMLButtonElement>('.workspace-tab-select')!;
    select.title = detail || name;
    select.setAttribute('aria-current', String(selected));
    const caption = select.querySelector('span')!;
    if (caption.textContent !== name) caption.textContent = name;
    const close = row.querySelector<HTMLButtonElement>('.workspace-tab-close')!;
    close.title = t('关闭{0}', [name]);
    close.setAttribute('aria-label', close.title);
    const previousStatus = select.querySelector<HTMLElement>('.workspace-tab-status');
    if (status) {
      const indicator = previousStatus ?? document.createElement('i');
      indicator.className = 'workspace-tab-status';
      indicator.title = status;
      indicator.setAttribute('role', 'img');
      indicator.setAttribute('aria-label', status);
      if (!previousStatus) select.append(indicator);
    } else previousStatus?.remove();
  }
  list.scrollTop = scrollTop;
  if (focusBeforeAdd && activeElement !== document.activeElement) activeElement?.focus({ preventScroll: true });
  if (focusSelector && !focused?.isConnected) (nav.querySelector<HTMLButtonElement>(focusSelector)
    ?? nav.querySelector<HTMLButtonElement>('[aria-current="true"]'))?.focus({ preventScroll: true });
}
