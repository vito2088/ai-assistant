import { invoke } from '@tauri-apps/api/core';
import { confirm } from '../../shared/app-dialog';
import { escapeHtml as esc, getLocale, h, t } from '../../shared/i18n';
import './disk-cleanup.css';

type Drive = { id: string; system: boolean; totalBytes: number; freeBytes: number; recycleBytes: number | null };
const categoryLabels = {
  largeFiles: '大文件',
  temporary: '用户临时文件',
  chrome: 'Chrome 缓存',
  edge: 'Edge 缓存',
  graphics: 'DirectX 着色器缓存',
  codexCache: 'Codex 缓存',
  codexLogs: 'Codex 诊断日志',
  claudeCodeCache: 'Claude Code 缓存',
  claudeCodeLogs: 'Claude Code 诊断日志',
} as const;
type Category = keyof typeof categoryLabels;
const agentCategories = new Set<Category>(['codexCache', 'codexLogs', 'claudeCodeCache', 'claudeCodeLogs']);
type FilePreview = { id: number; category: Category; path: string; bytes: number; modifiedMs: number };
type ScanResult = { files: FilePreview[]; truncated: boolean; unreadable: number };
type RemovalResult = {
  removed: number;
  removedBytes: number;
  skipped: number;
  failed: number;
  issues: { path: string; reason: string }[];
  freeBefore: number | null;
  freeAfter: number | null;
};

const pageSize = 50;

function size(bytes: number) {
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
  const unit = Math.min(units.length - 1, Math.floor(Math.log2(Math.max(1, bytes)) / 10));
  return `${new Intl.NumberFormat(getLocale(), { maximumFractionDigits: unit ? 1 : 0 }).format(bytes / 1024 ** unit)} ${units[unit]}`;
}

export class DiskCleanup {
  private drives: Drive[] = [];
  private driveId = '';
  private largeFiles = false;
  private loadingDrives = false;
  private request: string | null = null;
  private scan: ScanResult | null = null;
  private result: RemovalResult | null = null;
  private selected = new Set<number>();
  private category: Category | null = null;
  private page = 0;
  private issuePage = 0;
  private working: 'confirming' | 'removing' | null = null;
  private error = '';
  private panel: HTMLElement | null = null;

  constructor(private readonly changed: () => void) {}

  async open() {
    if (this.loadingDrives) { this.changed(); return; }
    this.loadingDrives = true;
    this.error = '';
    this.changed();
    try {
      await this.loadDrives();
    } catch (error) {
      this.error = t('无法读取磁盘。{0}', [t(String(error))]);
    } finally {
      this.loadingDrives = false;
      this.changed();
    }
  }

  private async loadDrives() {
    this.drives = await invoke<Drive[]>('disk_cleanup_drives');
    if (!this.drives.some(drive => drive.id === this.driveId)) {
      this.clearScan();
      this.driveId = (this.drives.find(drive => drive.system) ?? this.drives[0])?.id ?? '';
    }
  }

  mount(panel: HTMLElement | null) {
    if (this.panel && !panel && this.working !== 'removing') this.clearScan();
    this.panel = panel;
    if (panel) panel.onchange = event => {
      const input = event.target;
      if (input instanceof HTMLSelectElement && input.id === 'disk-cleanup-drive') {
        if (this.working || !this.drives.some(drive => drive.id === input.value)) return;
        this.clearScan();
        this.driveId = input.value;
        this.error = '';
        this.result = null;
        this.changed();
        this.panel?.querySelector<HTMLSelectElement>('#disk-cleanup-drive')?.focus({ preventScroll: true });
      }
      if (!(input instanceof HTMLInputElement) || !this.scan || this.working) return;
      if (input.hasAttribute('data-disk-page-select')) {
        for (const file of this.visibleFiles()) this.select(file.id, input.checked);
      } else if (input.dataset.diskCategory !== undefined) {
        const category = input.dataset.diskCategory as Category;
        for (const file of this.filesFor(category)) this.select(file.id, input.checked);
      } else if (input.dataset.diskFile !== undefined) {
        this.select(Number(input.dataset.diskFile), input.checked);
      }
      this.updateSelection(panel);
    };
    if (panel) this.updateSelection(panel);
  }

  private clearScan() {
    const request = this.request;
    this.request = null;
    this.scan = null;
    this.selected.clear();
    this.category = null;
    this.page = 0;
    if (request) void invoke('disk_cleanup_cancel', { request }).catch(() => {});
  }

  private select(id: number, checked: boolean) {
    if (checked) this.selected.add(id);
    else this.selected.delete(id);
  }

  private visibleFiles() {
    return this.filesFor(this.category).slice(this.page * pageSize, (this.page + 1) * pageSize);
  }

  private filesFor(category: Category | null) {
    const files = this.scan?.files ?? [];
    return category === null ? files : files.filter(file => file.category === category);
  }

  private selectionText() {
    const selectedBytes = this.scan?.files.reduce((sum, file) => sum + (this.selected.has(file.id) ? file.bytes : 0), 0) ?? 0;
    return t('已选 {0} 项，估算 {1}', [this.selected.size, size(selectedBytes)]);
  }

  private updateSelection(panel: HTMLElement) {
    const text = panel.querySelector('[data-disk-selection]');
    if (text) text.textContent = this.selectionText();
    const remove = panel.querySelector<HTMLButtonElement>('[data-action="tool-disk-remove"]');
    if (remove) remove.disabled = !this.selected.size || this.working !== null;
    panel.querySelectorAll<HTMLInputElement>('[data-disk-file]').forEach(input => {
      input.checked = this.selected.has(Number(input.dataset.diskFile));
    });
    panel.querySelectorAll<HTMLInputElement>('[data-disk-category]').forEach(input => {
      const files = this.filesFor(input.dataset.diskCategory as Category);
      const count = files.filter(file => this.selected.has(file.id)).length;
      input.checked = count > 0 && count === files.length;
      input.indeterminate = count > 0 && !input.checked;
    });
    const selectPage = panel.querySelector<HTMLInputElement>('[data-disk-page-select]');
    if (selectPage) {
      const visible = this.visibleFiles();
      const count = visible.filter(file => this.selected.has(file.id)).length;
      selectPage.checked = count === visible.length;
      selectPage.indeterminate = count > 0 && !selectPage.checked;
    }
  }

  private async startScan(largeFiles = false) {
    if (!this.driveId || this.working || (this.request && !this.scan)) return;
    this.clearScan();
    this.result = null;
    this.error = '';
    this.largeFiles = largeFiles;
    const request = crypto.randomUUID();
    this.request = request;
    this.changed();
    try {
      const scan = await invoke<ScanResult>('disk_cleanup_scan', { drive: this.driveId, request, largeFiles });
      if (this.request === request) this.scan = scan;
    } catch (error) {
      if (this.request === request) {
        this.clearScan();
        this.error = t('磁盘扫描失败。{0}', [t(String(error))]);
      }
    } finally {
      this.changed();
    }
  }

  private async remove() {
    if (!this.request || !this.scan || !this.selected.size || this.working) return;
    const request = this.request;
    const ids = [...this.selected];
    this.working = 'confirming';
    this.error = '';
    try {
      const selectedCategories = new Set(this.scan.files.filter(file => this.selected.has(file.id)).map(file => t(categoryLabels[file.category])));
      const labels = new Intl.ListFormat(getLocale()).format([...selectedCategories]);
      const review = this.largeFiles ? this.scan.files.filter(file => this.selected.has(file.id)).map(file => file.path).join('\n') : '';
      const accepted = await confirm(t('{0}。{1}。所选文件将永久删除，无法从回收站恢复。', [labels, this.selectionText()]) + (review ? `\n\n${review}` : ''), {
        title: t('清理选中的文件？'),
        kind: 'warning',
        okLabel: t('永久删除'),
        destructive: true,
        focusCancel: true,
      });
      if (!accepted || this.request !== request) return;
      this.working = 'removing';
      this.changed();
      this.result = await invoke<RemovalResult>('disk_cleanup_remove', { request, ids });
      this.issuePage = 0;
      try {
        await this.loadDrives();
      } catch {
        this.error = t('清理已结束。磁盘容量暂时无法刷新。');
      }
    } catch (error) {
      this.error = t('磁盘清理失败。{0}', [t(String(error))]);
    } finally {
      if (this.working === 'removing') this.clearScan();
      this.working = null;
      this.changed();
    }
  }

  async action(action: string, button: HTMLElement) {
    switch (action) {
      case 'tool-disk-reload': await this.open(); break;
      case 'tool-disk-large': await this.startScan(true); break;
      case 'tool-disk-scan': await this.startScan(); break;
      case 'tool-disk-cancel': this.clearScan(); this.changed(); break;
      case 'tool-disk-remove': await this.remove(); break;
      case 'tool-disk-filter': {
        const category = button.dataset.category as Category | undefined;
        if (category && !Object.hasOwn(categoryLabels, category)) break;
        this.category = category ?? null;
        this.page = 0;
        this.changed();
        this.panel?.querySelector<HTMLElement>('[data-disk-file-heading]')?.focus({ preventScroll: true });
        break;
      }
      case 'tool-disk-file-page': {
        const page = Number(button.dataset.page);
        if (this.scan && Number.isInteger(page) && page >= 0 && page < Math.ceil(this.filesFor(this.category).length / pageSize)) {
          this.page = page;
          this.changed();
          this.panel?.querySelector<HTMLElement>('[data-disk-file-heading]')?.focus({ preventScroll: true });
        }
        break;
      }
      case 'tool-disk-issue-page': {
        const page = Number(button.dataset.page);
        if (this.result && Number.isInteger(page) && page >= 0 && page < Math.ceil(this.result.issues.length / pageSize)) {
          this.issuePage = page;
          this.changed();
          this.panel?.querySelector<HTMLElement>('[data-disk-issue-heading]')?.focus({ preventScroll: true });
        }
        break;
      }
      case 'tool-disk-recycle':
      case 'tool-disk-storage':
        try {
          await invoke('disk_cleanup_open_system', { page: action === 'tool-disk-recycle' ? 'recycleBin' : 'storage' });
        } catch (error) {
          this.error = t(String(error));
          this.changed();
        }
        break;
    }
  }

  private pagination(kind: 'file' | 'issue', page: number, count: number) {
    const pages = Math.ceil(count / pageSize);
    if (pages < 2) return '';
    const button = (target: number, label: string, enabled: boolean) =>
      `<button type="button" class="open-button" data-action="tool-disk-${kind}-page" data-page="${target}" ${enabled ? '' : 'disabled'}>${h(label)}</button>`;
    return `<div class="disk-cleanup-pagination">${button(page - 1, '上一页', page > 0)}<span>${h('第 {0} / {1} 页', [page + 1, pages])}</span>${button(page + 1, '下一页', page < pages - 1)}</div>`;
  }

  private scanView(scan: ScanResult) {
    const count = scan.files.length;
    const bytes = scan.files.reduce((total, file) => total + file.bytes, 0);
    const formatter = new Intl.DateTimeFormat(getLocale(), { dateStyle: 'short' });
    const disabled = this.working ? 'disabled' : '';
    const visibleCount = this.filesFor(this.category).length;
    const categories = (Object.keys(categoryLabels) as Category[]).map(category => {
      const files = this.filesFor(category);
      if (!files.length) return '';
      const categoryBytes = files.reduce((total, file) => total + file.bytes, 0);
      return `<li class="disk-cleanup-category"><label><input type="checkbox" data-disk-category="${category}" ${disabled} />${h(categoryLabels[category])}</label>
        <span>${h('{0} 个文件，估算 {1}', [files.length, size(categoryBytes)])}</span>
        <button type="button" class="open-button" data-action="tool-disk-filter" data-category="${category}" aria-label="${h('查看「{0}」文件', [t(categoryLabels[category])])}" aria-pressed="${category === this.category}">${h('查看文件')}</button></li>`;
    }).join('');
    return `<p class="disk-cleanup-caption">${count ? h('{0} 个文件，估算 {1}', [count, size(bytes)]) : h('此盘没有符合条件的可清理文件')}</p>
      ${scan.truncated ? `<p class="disk-cleanup-caption">${h('每类最多列出体积最大的 5,000 个文件。清理后可再次扫描。')}</p>` : ''}
      ${scan.unreadable ? `<p class="disk-cleanup-caption">${h('扫描时有 {0} 个文件或目录无法读取。', [scan.unreadable])}</p>` : ''}
      ${count ? `${this.largeFiles ? `<p class="disk-review">${h('大文件可能包含个人资料，请逐项核对。删除后无法恢复。')}</p>` : `<ul class="disk-cleanup-categories" aria-label="${h('清理类别')}">${categories}</ul>
      <div class="disk-cleanup-row"><h4 data-disk-file-heading tabindex="-1">${h(this.category ? categoryLabels[this.category] : '全部文件')}</h4>
        ${this.category ? `<button type="button" class="open-button" data-action="tool-disk-filter">${h('查看全部文件')}</button>` : ''}</div>
      <label class="disk-cleanup-file disk-cleanup-select-page"><input type="checkbox" data-disk-page-select ${disabled} /><span>${h('选择本页')}</span></label>`}
      <ul class="disk-cleanup-files">${this.visibleFiles().map(file => `<li><label class="disk-cleanup-file">
        <input type="checkbox" data-disk-file="${file.id}" ${this.selected.has(file.id) ? 'checked' : ''} ${disabled} />
        <span class="disk-cleanup-path" title="${esc(file.path)}">${esc(file.path)}</span>
        <span class="disk-cleanup-file-date">${esc(formatter.format(file.modifiedMs))}</span><span>${size(file.bytes)}</span>
      </label></li>`).join('')}</ul>
      ${this.pagination('file', this.page, visibleCount)}
      <div class="disk-cleanup-selection"><span data-disk-selection aria-live="polite">${esc(this.selectionText())}</span><button type="button" class="primary small disk-cleanup-remove" data-action="tool-disk-remove" ${this.selected.size && !this.working ? '' : 'disabled'}>${h('清理所选')}</button></div>` : ''}`;
  }

  private resultView(result: RemovalResult) {
    const space = result.freeBefore !== null && result.freeAfter !== null
      ? h('可用空间从 {0} 变为 {1}', [size(result.freeBefore), size(result.freeAfter)])
      : h('当前无法读取清理前后的可用空间');
    return `<section class="disk-cleanup-card disk-cleanup-result" aria-label="${h('清理结果')}">
      <h3>${h('清理结果')}</h3>
      <p role="status">${h('已删除 {0} 项（{1}），跳过 {2} 项，失败 {3} 项。', [result.removed, size(result.removedBytes), result.skipped, result.failed])}</p><p>${space}</p>
      ${result.issues.length ? `<h4 data-disk-issue-heading tabindex="-1">${h('跳过和失败明细')}</h4><ul class="disk-cleanup-files">
        ${result.issues.slice(this.issuePage * pageSize, (this.issuePage + 1) * pageSize).map(issue => `<li class="disk-cleanup-file"><span class="disk-cleanup-path" title="${esc(issue.path)}">${esc(issue.path)}</span><span>${h(issue.reason)}</span></li>`).join('')}</ul>${this.pagination('issue', this.issuePage, result.issues.length)}` : ''}
    </section>`;
  }

  view() {
    const drive = this.drives.find(drive => drive.id === this.driveId);
    const scanning = this.request !== null && this.scan === null;
    const used = drive ? Math.max(0, drive.totalBytes - drive.freeBytes) : 0;
    return `<div class="disk-cleanup" data-disk-cleanup>
      <div class="disk-cleanup-heading"><h2>${h('磁盘清理')}</h2>${this.loadingDrives ? `<span class="loading-state" role="status">${h('正在读取磁盘…')}</span>` : ''}</div>
      ${this.error ? `<p class="form-error" role="alert">${esc(this.error)}</p>` : ''}
      ${drive ? `<section class="disk-cleanup-card">
        <label class="disk-cleanup-drive-label" for="disk-cleanup-drive">${h('选择磁盘')}</label>
        <select id="disk-cleanup-drive" ${this.working ? 'disabled' : ''}>${this.drives.map(item => `<option value="${esc(item.id)}" ${item.id === drive.id ? 'selected' : ''}>${item.system ? h('{0}（系统盘）', [item.id]) : esc(item.id)} · ${h('可用 {0}', [size(item.freeBytes)])}</option>`).join('')}</select>
        <meter min="0" max="${Math.max(1, drive.totalBytes)}" value="${used}" aria-label="${h('磁盘已用空间')}"></meter>
        <div class="disk-cleanup-capacity"><span>${h('可用 {0}', [size(drive.freeBytes)])}</span><span>${h('总容量 {0}', [size(drive.totalBytes)])}</span></div>
      </section>
      <section class="disk-cleanup-card">
        <div class="disk-cleanup-row"><div><h3>${h('大文件')} · ≥ 100 MiB</h3><p>${h('按大小列出常见压缩包、视频、ISO 和 MSI 安装包，跳过系统、隐藏和链接目录。')}</p></div>
        <button type="button" class="primary small" data-action="tool-disk-large" ${scanning || this.working ? 'disabled' : ''}>${h('扫描大文件')}</button></div>
        <div class="disk-cleanup-row"><div><h3>${h('可清理的文件')}</h3><p>${h('扫描临时文件、浏览器和 DirectX 缓存，以及 Codex、Claude Code 的缓存和旧诊断日志。')}</p></div>
        <button type="button" class="open-button" data-action="tool-disk-scan" ${scanning || this.working ? 'disabled' : ''}>${h('扫描可清理文件')}</button></div>
        ${scanning ? `<div class="disk-cleanup-row"><p class="loading-state" role="status">${h(this.largeFiles ? '正在扫描大文件…' : '正在扫描可清理文件…')}</p><button type="button" class="open-button" data-action="tool-disk-cancel">${h('取消扫描')}</button></div>` : ''}
        ${this.scan?.files.some(file => file.category === 'chrome' || file.category === 'edge') ? `<p>${h('清理浏览器缓存前，请完全退出对应浏览器，包括后台进程。')}</p>` : ''}
        ${this.scan?.files.some(file => agentCategories.has(file.category)) ? `<p>${h('清理 AI 工具前，请完全退出对应程序及后台任务。最近 7 天的诊断日志会保留。')}</p>` : ''}
        ${this.working === 'removing' ? `<progress aria-label="${h('正在清理文件…')}"></progress><p role="status">${h('正在清理文件…')}</p>` : this.scan ? this.scanView(this.scan) : ''}
      </section>` : this.loadingDrives ? '' : `<p>${h('没有可读取的本地磁盘')}</p><button type="button" class="open-button" data-action="tool-disk-reload">${h('重新读取')}</button>`}
      ${this.result ? this.resultView(this.result) : ''}
      <section class="disk-cleanup-card">
        <div class="disk-cleanup-row"><div><h3>${h('回收站')}</h3><p>${drive?.recycleBytes != null ? h('所选磁盘占用 {0}', [size(drive.recycleBytes)]) : h('在回收站中查看文件')}</p></div><button type="button" class="open-button" data-action="tool-disk-recycle">${h('打开回收站')}</button></div>
        <div class="disk-cleanup-row"><div><h3>${h('系统清理')}</h3><p>${h('使用 Windows 清理建议处理更新残留和系统文件。')}</p></div><button type="button" class="open-button" data-action="tool-disk-storage">${h('打开 Windows 存储设置')}</button></div>
      </section>
    </div>`;
  }
}
