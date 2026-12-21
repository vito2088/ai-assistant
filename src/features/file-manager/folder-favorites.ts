import { escapeHtml as esc, h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';

type Favorite = { path: string; name: string };
const storageKey = 'file_manager_favorites';
const windows = navigator.userAgent.includes('Windows');

export function directoryKey(path: string) {
  return windows ? path.replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase() : path.replace(/\/+$/, '');
}

function readFavorites(): Favorite[] {
  try {
    const rows = JSON.parse(localStorage.getItem(storageKey) ?? '[]');
    if (Array.isArray(rows)) return rows.filter(row => row && typeof row.path === 'string' && row.path
      && typeof row.name === 'string' && row.name.trim());
  } catch { /* Start with an empty bar if local storage is unavailable. */ }
  return [];
}

export class FolderFavorites {
  private items = readFavorites();

  constructor(private readonly notify: (message: string) => void) {}

  has(path: string) {
    return this.items.some(row => directoryKey(row.path) === directoryKey(path));
  }

  toggle(path: string) {
    const name = path.split(windows ? /[\\/]/ : '/').filter(Boolean).at(-1) || path;
    const items = this.has(path)
      ? this.items.filter(row => directoryKey(row.path) !== directoryKey(path))
      : [...this.items, { path, name }];
    this.save(items);
  }

  private save(items: Favorite[]) {
    try {
      localStorage.setItem(storageKey, JSON.stringify(items));
      this.items = items;
      return true;
    } catch {
      this.notify(t('无法保存文件夹收藏'));
      return false;
    }
  }

  renderToggle(root: HTMLElement, path?: string) {
    const toggle = root.querySelector<HTMLButtonElement>('[data-files="favorite"]')!;
    const active = !!path && this.has(path);
    toggle.hidden = !path;
    toggle.setAttribute('aria-pressed', String(active));
    toggle.title = t(active ? '取消收藏' : '收藏当前文件夹');
    toggle.setAttribute('aria-label', toggle.title);
    toggle.innerHTML = svgIcon('bookmark');
  }

  renderSidebar(nav: HTMLElement, path: string | null) {
    let bar = nav.querySelector<HTMLElement>('.files-favorites');
    if (!bar) {
      bar = document.createElement('section');
      bar.className = 'files-favorites';
      bar.innerHTML = `<header><strong></strong><button type="button" data-files="manage-favorites" aria-haspopup="dialog">${svgIcon('list')}</button></header>
        <div class="files-favorite-links"></div>`;
      nav.querySelector('.workspace-tabs-heading')!.before(bar);
    }
    bar.hidden = !this.items.length;
    bar.querySelector('strong')!.textContent = t('文件夹收藏');
    const manage = bar.querySelector('button')!;
    manage.title = t('管理收藏');
    manage.setAttribute('aria-label', manage.title);
    const links = bar.querySelector<HTMLElement>('.files-favorite-links')!;
    const current = path === null ? null : directoryKey(path);
    const buttons = new Map(Array.from(links.querySelectorAll('button'), button => [button.dataset.path, button]));
    let next = links.firstElementChild;
    for (const row of this.items) {
      const button = buttons.get(row.path) ?? document.createElement('button');
      buttons.delete(row.path);
      if (!button.dataset.path) {
        button.type = 'button';
        button.className = 'workspace-tab-select';
        button.dataset.files = 'visit-favorite';
        button.dataset.path = row.path;
        button.title = row.path;
        button.innerHTML = svgIcon('folder') + '<span></span>';
      }
      const label = button.querySelector('span')!;
      if (label.textContent !== row.name) label.textContent = row.name;
      if (directoryKey(row.path) === current) button.setAttribute('aria-current', 'location');
      else button.removeAttribute('aria-current');
      if (button !== next) links.insertBefore(button, next);
      next = button.nextElementSibling;
    }
    for (const button of buttons.values()) button.remove();
  }

  manage(refresh: () => void) {
    const draft = this.items.map(row => ({ ...row }));
    const dialog = document.createElement('dialog');
    dialog.className = 'files-name-dialog files-favorites-dialog';
    dialog.setAttribute('aria-labelledby', 'files-favorites-heading');
    dialog.innerHTML = `<form>
      <h2 id="files-favorites-heading">${h('管理收藏')}</h2>
      <p>${h('修改名称或移除收藏不会更改磁盘上的文件夹。')}</p>
      <ol></ol>
      <div><button type="button" data-cancel>${h('取消')}</button><button type="submit" class="primary">${h('保存')}</button></div>
    </form>`;
    const list = dialog.querySelector('ol')!;
    const render = () => {
      list.innerHTML = draft.length ? draft.map((row, index) => `<li data-index="${index}">
        <label><input value="${esc(row.name)}" required aria-label="${h('收藏名称')}" autocomplete="off">
          <span title="${esc(row.path)}">${esc(row.path)}</span></label>
        <button type="button" data-move="-1" title="${h('上移')}" aria-label="${h('上移')}" ${index ? '' : 'disabled'}>${svgIcon('arrow-up')}</button>
        <button type="button" data-move="1" title="${h('下移')}" aria-label="${h('下移')}" ${index === draft.length - 1 ? 'disabled' : ''}>${svgIcon('arrow-down')}</button>
        <button type="button" data-remove title="${h('取消收藏')}" aria-label="${h('取消收藏')}">${svgIcon('close')}</button>
      </li>`).join('') : `<li>${h('暂无收藏的文件夹')}</li>`;
    };
    list.addEventListener('input', event => {
      const input = event.target as HTMLInputElement;
      draft[Number(input.closest('li')!.dataset.index)].name = input.value.trim();
      input.setCustomValidity(input.value.trim() ? '' : t('请输入收藏名称'));
    });
    list.addEventListener('click', event => {
      const button = (event.target as Element).closest('button');
      if (!button || button.disabled) return;
      const index = Number(button.closest('li')!.dataset.index);
      const [row] = draft.splice(index, 1);
      const target = index + Number(button.dataset.move || 0);
      if (!button.hasAttribute('data-remove')) draft.splice(target, 0, row);
      render();
      list.children[Math.min(target, draft.length - 1)]?.querySelector('input')?.focus();
    });
    dialog.querySelector('[data-cancel]')!.addEventListener('click', () => dialog.close());
    dialog.addEventListener('submit', event => {
      event.preventDefault();
      if (!this.save(draft)) return;
      dialog.close();
      refresh();
    });
    dialog.addEventListener('close', () => dialog.remove(), { once: true });
    render();
    document.body.append(dialog);
    dialog.showModal();
  }
}
