import { escapeHtml as esc, h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import { createBookmarkFolder, listBookmarks, saveBookmark, type Bookmark, type BookmarkLibrary } from './browser-api';

type Page = Pick<Bookmark, 'title' | 'url'>;
type BookmarkPosition = 'sidebar' | 'top';
const positionKey = 'browser_bookmark_position';

function savedPosition(): BookmarkPosition {
  try { return localStorage.getItem(positionKey) === 'top' ? 'top' : 'sidebar'; }
  catch { return 'sidebar'; }
}

export class BrowserBookmarks {
  private dialog: HTMLDialogElement | null = null;
  private dock = document.createElement('section');
  private host: HTMLElement | null = null;
  private position = savedPosition();
  private library?: BookmarkLibrary;
  private loading?: Promise<BookmarkLibrary>;

  constructor(private readonly notify: (message: string) => void, private readonly openUrl: (url: string) => void) {
    this.dock.className = 'browser-quick-bookmarks';
    this.dock.addEventListener('click', event => {
      const button = (event.target as Element).closest<HTMLButtonElement>('button');
      if (!button) return;
      if (button.hasAttribute('data-bookmark-manage')) {
        this.open();
      } else if (button.dataset.bookmarkFolder) {
        this.open(undefined, Number(button.dataset.bookmarkFolder));
      } else {
        const bookmark = this.library?.bookmarks.find(item => item.id === Number(button.dataset.bookmarkId));
        if (bookmark) this.openUrl(bookmark.url);
      }
    });
  }

  mount(host: HTMLElement) {
    if (this.host !== host || !host.contains(this.dock)) {
      this.host = host;
      this.renderDock();
    }
    if (!this.library && !this.loading) void this.load().catch(() => {});
  }

  private load() {
    const request = listBookmarks().then(library => {
      if (this.loading === request) {
        this.library = library;
        this.renderDock();
      }
      return library;
    }).finally(() => {
      if (this.loading === request) this.loading = undefined;
    });
    this.loading = request;
    return request;
  }

  private renderDock() {
    const target = this.host?.querySelector(`[data-bookmark-dock="${this.position}"]`);
    if (!target) return;
    const folders = this.library?.folders ?? [];
    const bookmarks = this.library?.bookmarks.filter(bookmark => bookmark.folderId === null) ?? [];
    this.dock.hidden = !folders.length && !bookmarks.length;
    this.dock.setAttribute('aria-label', t('书签'));
    this.dock.innerHTML = `
      ${this.position === 'sidebar' ? `<div class="browser-quick-heading"><button type="button" data-bookmark-manage aria-haspopup="dialog" title="${h('管理书签')}">${h('书签')}</button></div>` : ''}
      <div class="browser-quick-items">
        ${folders.map(folder => `<button type="button" data-bookmark-folder="${folder.id}" title="${esc(folder.name)}" aria-haspopup="dialog">${svgIcon('folder')}<span>${esc(folder.name)}</span></button>`).join('')}
        ${bookmarks.map(bookmark => `<button type="button" data-bookmark-id="${bookmark.id}" title="${esc(bookmark.url)}">${svgIcon('bookmark')}<span>${esc(bookmark.title)}</span></button>`).join('')}
      </div>`;
    if (this.dock.parentElement !== target) target.append(this.dock);
  }

  close() {
    const dialog = this.dialog;
    if (!dialog) return;
    this.dialog = null;
    dialog.close();
    dialog.remove();
  }

  open(page?: Page, initialFolder: number | null = null) {
    if (this.dialog) return;
    const dialog = document.createElement('dialog');
    dialog.className = 'browser-bookmarks';
    dialog.setAttribute('aria-labelledby', 'browser-bookmark-heading');
    dialog.innerHTML = `<header>
      <h2 id="browser-bookmark-heading">${page ? h('保存书签') : h('书签')}</h2>
      <button type="button" data-bookmark-close aria-label="${h('关闭')}" autofocus>${svgIcon('close')}</button>
    </header>
    <div class="browser-bookmark-body">
      ${page ? '' : `<label class="browser-bookmark-position">${h('书签显示位置')}
        <select name="position">
          <option value="sidebar" ${this.position === 'sidebar' ? 'selected' : ''}>${h('左侧标签页栏')}</option>
          <option value="top" ${this.position === 'top' ? 'selected' : ''}>${h('浏览器顶部')}</option>
        </select>
      </label>`}
      <p class="loading-state browser-bookmark-message" role="status">${h('正在加载书签…')}</p>
      <fieldset hidden>
        ${page ? `<form id="browser-bookmark-save"><label>${h('名称')}<input name="title" maxlength="500"></label>
          <p class="browser-bookmark-url" title="${esc(page.url)}">${esc(page.url)}</p></form>` : ''}
        <label>${page ? h('保存到') : h('文件夹')}<select name="folder" ${page ? 'form="browser-bookmark-save"' : ''}></select></label>
        ${page ? '' : '<ul class="browser-bookmark-list"></ul>'}
        <details><summary>${svgIcon('add')}${h('新建书签文件夹')}</summary>
          <form class="browser-bookmark-folder-form"><input name="name" required maxlength="100" aria-label="${h('文件夹名称')}" placeholder="${h('文件夹名称')}"><button type="submit">${h('创建')}</button></form>
        </details>
      </fieldset>
    </div>
    ${page ? `<footer hidden><button type="button" data-bookmark-close>${h('取消')}</button><button type="submit" form="browser-bookmark-save" class="primary">${h('保存')}</button></footer>` : ''}`;

    const fields = dialog.querySelector('fieldset')!;
    const footer = dialog.querySelector('footer');
    const buttons = dialog.querySelectorAll<HTMLButtonElement>('header button, footer button');
    const setBusy = (busy: boolean) => {
      fields.disabled = busy;
      buttons.forEach(button => { button.disabled = busy; });
    };
    const select = fields.querySelector('select')!;
    const position = dialog.querySelector<HTMLSelectElement>('[name="position"]');
    position?.addEventListener('change', () => {
      this.position = position.value === 'top' ? 'top' : 'sidebar';
      try { localStorage.setItem(positionKey, this.position); } catch { /* Keep the current placement if storage is unavailable. */ }
      this.renderDock();
    });
    const list = dialog.querySelector('ul');
    const title = dialog.querySelector<HTMLInputElement>('[name="title"]');
    const folderName = dialog.querySelector<HTMLInputElement>('[name="name"]')!;
    const status = dialog.querySelector<HTMLElement>('[role="status"]')!;
    const setStatus = (message: string) => { status.classList.remove('loading-state'); status.textContent = message; status.hidden = !message; };
    let library: BookmarkLibrary;

    const renderList = () => {
      if (!list) return;
      const folderId = select.value ? Number(select.value) : null;
      const folders = folderId === null ? library.folders.map(folder => `<li><button type="button" data-bookmark-folder="${folder.id}">
        ${svgIcon('folder')}<strong>${esc(folder.name)}</strong>${svgIcon('arrow-right')}</button></li>`).join('') : '';
      const bookmarks = library.bookmarks.filter(bookmark => bookmark.folderId === folderId).map(bookmark =>
        `<li><button type="button" data-bookmark-id="${bookmark.id}" title="${esc(bookmark.url)}">${svgIcon('bookmark')}
          <span><strong>${esc(bookmark.title)}</strong><small>${esc(bookmark.url)}</small></span></button></li>`).join('');
      list.innerHTML = (folders + bookmarks) || `<li class="browser-bookmark-empty">${h('暂无书签')}</li>`;
    };

    const renderFolders = (folderId: number | null) => {
      select.innerHTML = `<option value="">${h('书签根目录')}</option>${library.folders
        .map(folder => `<option value="${folder.id}">${esc(folder.name)}</option>`).join('')}`;
      select.value = folderId === null ? '' : String(folderId);
      renderList();
    };

    select.addEventListener('change', renderList);
    dialog.addEventListener('click', event => {
      const button = (event.target as Element).closest('button');
      if (!button || fields.disabled) return;
      if (button.hasAttribute('data-bookmark-close')) this.close();
      if (button.dataset.bookmarkFolder) {
        select.value = button.dataset.bookmarkFolder;
        renderList();
        select.focus();
      }
      if (button.dataset.bookmarkId) {
        const bookmark = library.bookmarks.find(item => item.id === Number(button.dataset.bookmarkId));
        if (!bookmark) return;
        this.close();
        this.openUrl(bookmark.url);
      }
    });
    dialog.addEventListener('submit', async event => {
      event.preventDefault();
      if (fields.disabled || fields.hidden) return;
      setBusy(true);
      setStatus('');
      try {
        if (event.target === folderName.form) {
          const folder = await createBookmarkFolder(folderName.value);
          void this.load().catch(() => {});
          if (!dialog.open) return;
          if (!library.folders.some(item => item.id === folder.id)) library = { ...library, folders: [...library.folders, folder] };
          renderFolders(folder.id);
          folderName.value = '';
          dialog.querySelector('details')!.open = false;
        } else if (page && title) {
          await saveBookmark(page.url, title.value, select.value ? Number(select.value) : null);
          void this.load().catch(() => {});
          this.notify(t('书签已保存'));
          if (this.dialog === dialog) this.close();
        }
      } catch (error) {
        if (dialog.open) setStatus(t('书签操作失败：{0}', [t(String(error))]));
      } finally {
        setBusy(false);
        if (dialog.open && event.target === folderName.form) {
          (folderName.closest('details')?.hasAttribute('open') ? folderName : select).focus();
        }
      }
    });
    dialog.addEventListener('cancel', event => {
      event.preventDefault();
      if (!fields.disabled) this.close();
    });
    document.body.append(dialog);
    this.dialog = dialog;
    dialog.showModal();
    void (this.loading ?? this.load()).then(result => {
      if (!dialog.open) return;
      library = result;
      const saved = page && library.bookmarks.find(bookmark => bookmark.url === page.url);
      if (title && page) title.value = saved?.title || page.title || new URL(page.url).hostname;
      renderFolders(saved?.folderId ?? (library.folders.some(folder => folder.id === initialFolder) ? initialFolder : null));
      fields.hidden = false;
      if (footer) footer.hidden = false;
      setStatus('');
      (title ?? select).focus({ preventScroll: true });
    }).catch(error => {
      if (dialog.open) setStatus(t('书签操作失败：{0}', [t(String(error))]));
    });
  }
}
