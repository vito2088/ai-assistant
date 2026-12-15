import { confirm as confirmDialog } from '../../shared/app-dialog';
import { escapeHtml as esc, getLocale, h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';

type Visit = { url: string; title: string; typed: string; time: number };
const storageKey = 'browser_history_v1';
const limit = 300;

function validUrl(value: string) {
  if (typeof value !== 'string' || value.length > 4096) return false;
  try {
    const url = new URL(value);
    return ['http:', 'https:'].includes(url.protocol) && !url.username && !url.password;
  } catch { return false; }
}

function load(): Visit[] {
  try {
    const rows = JSON.parse(localStorage.getItem(storageKey) || '[]');
    if (Array.isArray(rows)) return rows.filter(row => row && validUrl(row.url)
      && typeof row.title === 'string' && typeof row.typed === 'string'
      && typeof row.time === 'number' && Number.isFinite(new Date(row.time).getTime())).slice(0, limit);
  } catch { /* Keep browsing available even when storage is unavailable. */ }
  return [];
}

function label(row: Visit) {
  return row.title || row.typed || new URL(row.url).host;
}

function details(row: Visit) {
  return `<span class="browser-visit"><strong>${esc(label(row))}</strong><small>${esc(row.url)}</small></span>`;
}

export class BrowserHistory {
  private visits = load();
  private dialog?: HTMLDialogElement;
  private address!: HTMLInputElement;
  private suggestions!: HTMLElement;
  private recent!: HTMLElement;
  private selected = -1;
  private storageWarning = false;

  constructor(private readonly openUrl: (url: string) => void, private readonly notify: (message: string) => void) {}

  mount(root: HTMLElement) {
    this.address = root.querySelector<HTMLInputElement>('#browser-address')!;
    this.suggestions = root.querySelector<HTMLElement>('#browser-suggestions')!;
    this.recent = root.querySelector<HTMLElement>('.browser-recent')!;
    this.address.addEventListener('click', () => this.suggest(this.address.value));
    this.address.addEventListener('input', () => this.suggest(this.address.value));
    this.address.addEventListener('keydown', event => this.keydown(event));
    this.address.addEventListener('blur', () => this.dismiss());
    // Keep focus on the input until the clicked option is activated.
    this.suggestions.addEventListener('mousedown', event => event.preventDefault());
    this.suggestions.addEventListener('click', event => this.follow(event));
    this.recent.addEventListener('mousedown', event => {
      if (!this.suggestions.hidden && (event.target as Element).closest('button')) event.preventDefault();
    });
    this.recent.addEventListener('click', event => this.follow(event));
    root.querySelector('[data-history-open]')!.addEventListener('click', () => this.open());
    this.renderRecent();
  }

  visit(url: string, title = '', typed = '') {
    if (!validUrl(url)) return;
    const previous = this.visits.find(row => row.url === url);
    this.visits = this.visits.filter(row => row !== previous);
    this.visits.unshift({ url, title: title || previous?.title || '', typed: typed || previous?.typed || '', time: Date.now() });
    this.visits.length = Math.min(limit, this.visits.length);
    this.save();
  }

  updateTitle(url: string, title: string) {
    const row = this.visits.find(entry => entry.url === url);
    if (!row || !title || row.title === title) return;
    row.title = title;
    this.save();
  }

  private save() {
    try {
      if (this.visits.length) localStorage.setItem(storageKey, JSON.stringify(this.visits));
      else localStorage.removeItem(storageKey);
      this.storageWarning = false;
    } catch {
      if (!this.storageWarning) this.notify(t('无法保存历史记录的更改'));
      this.storageWarning = true;
    }
    this.renderRecent();
    if (this.dialog) this.renderHistory(this.dialog);
  }

  private matches(query: string) {
    const text = query.trim().toLowerCase();
    return text ? this.visits.filter(row => [row.title, row.typed, row.url].some(value => value.toLowerCase().includes(text))) : this.visits;
  }

  private renderRecent() {
    const hosts = new Set<string>();
    const sites: string[] = [];
    for (const row of [...this.visits.filter(item => item.typed), ...this.visits.filter(item => !item.typed)]) {
      const url = new URL(row.url);
      const host = url.host.replace(/^www\./, '');
      if (hosts.has(host)) continue;
      hosts.add(host);
      sites.push(`<button type="button" data-visit="${esc(row.url)}" title="${esc(row.url)}">
        <span aria-hidden="true">${esc(host[0].toUpperCase())}</span>
        <strong>${esc(row.title || host)}</strong><small>${esc(row.title ? host : url.origin + (url.pathname === '/' ? '' : url.pathname))}</small></button>`);
      if (sites.length === 8) break;
    }
    this.recent.hidden = !sites.length;
    this.recent.innerHTML = sites.length ? `<header><strong>${h('最近访问')}</strong>
      <button type="button" data-history-all>${h('历史记录')}${svgIcon('arrow-right')}</button></header>
      <div>${sites.join('')}</div>` : '';
  }

  private follow(event: Event) {
    const button = (event.target as Element).closest('button');
    if (button?.hasAttribute('data-history-all')) this.open();
    const url = button?.dataset.visit;
    if (url) {
      this.close();
      this.openUrl(url);
    }
  }

  dismiss() {
    if (!this.suggestions) return;
    this.selected = -1;
    this.suggestions.hidden = true;
    this.suggestions.replaceChildren();
    this.address.setAttribute('aria-expanded', 'false');
    this.address.removeAttribute('aria-activedescendant');
  }

  private suggest(query: string) {
    this.dismiss();
    const rows = this.matches(query).slice(0, 6);
    if (!rows.length) return;
    this.suggestions.innerHTML = rows.map((row, index) => `<button type="button" role="option" tabindex="-1"
      id="browser-option-${index}" data-visit="${esc(row.url)}" aria-selected="false">
      ${svgIcon('history')}${details(row)}</button>`).join('');
    this.suggestions.hidden = false;
    this.suggestions.scrollTop = 0;
    this.address.setAttribute('aria-expanded', 'true');
  }

  private keydown(event: KeyboardEvent) {
    if (event.isComposing) return;
    if (event.key === 'Escape') { this.dismiss(); return; }
    if (event.key === 'Enter' && this.selected >= 0) {
      event.preventDefault();
      this.suggestions.querySelectorAll('button')[this.selected]?.click();
      return;
    }
    if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
    if (this.suggestions.hidden) this.suggest(this.address.value);
    const options = this.suggestions.querySelectorAll('button');
    if (!options.length) return;
    event.preventDefault();
    options[this.selected]?.setAttribute('aria-selected', 'false');
    const down = event.key === 'ArrowDown';
    this.selected = this.selected < 0 ? (down ? 0 : options.length - 1)
      : (this.selected + (down ? 1 : -1) + options.length) % options.length;
    const option = options[this.selected];
    option.setAttribute('aria-selected', 'true');
    this.address.setAttribute('aria-activedescendant', option.id);
    option.scrollIntoView({ block: 'nearest' });
  }

  close() {
    this.dismiss();
    this.dialog?.close();
    this.dialog?.remove();
    this.dialog = undefined;
  }

  private open() {
    if (this.dialog) return;
    this.dismiss();
    const dialog = document.createElement('dialog');
    dialog.className = 'browser-history';
    dialog.setAttribute('aria-labelledby', 'browser-history-heading');
    dialog.innerHTML = `<header><h2 id="browser-history-heading">${h('历史记录')}</h2>
      <button type="button" data-history-clear>${svgIcon('trash')}${h('清空历史记录')}</button>
      <button type="button" data-history-close aria-label="${h('关闭')}">${svgIcon('close')}</button></header>
      <input type="search" placeholder="${h('搜索历史记录')}" aria-label="${h('搜索历史记录')}" autofocus>
      <ul></ul>`;
    this.dialog = dialog;
    dialog.querySelector('input')!.addEventListener('input', () => this.renderHistory(dialog));
    dialog.addEventListener('cancel', event => { event.preventDefault(); this.close(); });
    dialog.addEventListener('click', async event => {
      const button = (event.target as Element).closest('button');
      if (!button) return;
      if (button.hasAttribute('data-history-close')) this.close();
      else if (button.hasAttribute('data-history-clear')) {
        const accepted = await confirmDialog(t('清空全部浏览历史？新标签页和地址栏中的历史推荐也会移除，书签会保留。'),
          { title: t('清空历史记录'), okLabel: t('清空'), destructive: true });
        if (!accepted || this.dialog !== dialog) return;
        this.visits = [];
        this.save();
      } else if (button.dataset.removeVisit) {
        this.visits = this.visits.filter(row => row.url !== button.dataset.removeVisit);
        this.save();
      } else this.follow(event);
    });
    this.renderHistory(dialog);
    document.body.append(dialog);
    dialog.showModal();
  }

  private renderHistory(dialog: HTMLDialogElement) {
    const rows = this.matches(dialog.querySelector('input')!.value);
    dialog.querySelector<HTMLButtonElement>('[data-history-clear]')!.disabled = !this.visits.length;
    const date = new Intl.DateTimeFormat(getLocale(), { dateStyle: 'short', timeStyle: 'short' });
    dialog.querySelector('ul')!.innerHTML = rows.length ? rows.map(row => `<li>
      <button type="button" data-visit="${esc(row.url)}" title="${esc(row.url)}">
        ${details(row)}<time>${esc(date.format(row.time))}</time></button>
      <button type="button" data-remove-visit="${esc(row.url)}" aria-label="${h('删除记录：{0}', [label(row)])}" title="${h('删除')}">${svgIcon('close')}</button>
    </li>`).join('') : `<li class="browser-history-empty">${this.visits.length ? h('没有匹配的历史记录') : h('暂无历史记录')}</li>`;
  }
}
