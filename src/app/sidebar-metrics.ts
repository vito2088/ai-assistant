import { invoke } from '@tauri-apps/api/core';
import { h, t } from '../shared/i18n';

type Metrics = {
  cpuPercent: number | null;
  memoryUsed: number | null;
  memoryTotal: number | null;
  diskPercent: number | null;
  downloadBps: number | null;
  uploadBps: number | null;
  cpuTemperatureC: number | null;
};

function speed(bytes: number | null | undefined) {
  if (bytes == null) return '—';
  const units = ['B/s', 'KB/s', 'MB/s', 'GB/s', 'TB/s'];
  let i = 0;
  while (Math.round(bytes) >= 1000 && i < units.length - 1) {
    bytes /= 1000;
    i++;
  }
  return `${bytes.toFixed(i && bytes < 10 ? 1 : 0)} ${units[i]}`;
}

export class SidebarMetrics {
  private enabled = true;
  private root: HTMLElement | null = null;
  private sample: Metrics | null = null;
  private timer?: number;
  private pending = false;

  constructor() {
    try { this.enabled = localStorage.getItem('sidebar_metrics_visible') !== 'false'; }
    catch { /* Use the default when storage is unavailable. */ }
    document.addEventListener('visibilitychange', () => this.sync());
  }

  get visible() { return this.enabled; }

  set visible(value: boolean) {
    this.enabled = value;
    if (!value) this.mount(null);
    try {
      if (value) localStorage.removeItem('sidebar_metrics_visible');
      else localStorage.setItem('sidebar_metrics_visible', 'false');
    } catch { /* Keep the preference for this session. */ }
  }

  mount(root: HTMLElement | null) {
    if (!this.enabled) root = null;
    this.root = root;
    if (root) {
      root.setAttribute('role', 'group');
      root.setAttribute('aria-label', t('系统状态'));
      root.innerHTML = `
        <span class="local-status"><i></i>${h('本机')}</span>
        <div data-metric="cpu"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2 12h5l3-8 4 16 3-8h5"/></svg><span>CPU</span><strong></strong></div>
        <div data-metric="memory"><svg viewBox="0 0 24 24" aria-hidden="true"><rect x="5" y="5" width="14" height="14" rx="2"/><path d="M9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3m14-6h3m-3 6h3M9 9h6v6H9z"/></svg><span>${h('内存')}</span><strong></strong></div>
        <div data-metric="disk"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m3 14 3-8a2 2 0 0 1 2-1h8a2 2 0 0 1 2 1l3 8"/><rect x="3" y="13" width="18" height="6" rx="2"/><path d="M7 16h.01m4 0h.01"/></svg><span>${h('磁盘')}</span><strong></strong></div>
        <div data-metric="temperature"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 14V5a3 3 0 0 1 6 0v9a5 5 0 1 1-6 0ZM12 10v7m6-11h2m-2 4h1"/><circle cx="12" cy="17" r="1"/></svg><span>${h('CPU 温度')}</span><strong></strong></div>
        <div data-metric="download"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m6 14 6 6 6-6m-6 6V4"/></svg><span>${h('下载')}</span><strong></strong></div>
        <div data-metric="upload"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m6 10 6-6 6 6m-6-6v16"/></svg><span>${h('上传')}</span><strong></strong></div>`;
      this.paint();
    }
    this.sync();
  }

  private sync() {
    if (!this.root || document.hidden) {
      window.clearTimeout(this.timer);
      this.timer = undefined;
      this.sample = null;
    } else if (!this.pending && this.timer === undefined) {
      void this.refresh();
    }
  }

  private async refresh() {
    this.timer = undefined;
    this.pending = true;
    const sample = await invoke<Metrics>('system_metrics').catch(() => null);
    this.pending = false;
    if (!this.root || document.hidden) return;
    this.sample = sample;
    this.paint();
    this.timer = window.setTimeout(() => this.refresh(), 1000);
  }

  private paint() {
    const root = this.root!;
    const sample = this.sample;
    const set = (name: string, value: string, title: string) => {
      const row = root.querySelector<HTMLElement>(`[data-metric="${name}"]`)!;
      row.title = title;
      row.querySelector('strong')!.textContent = value;
    };
    const usage = (name: string, label: string, percent?: number | null, detail?: string) => {
      const n = percent == null ? null : Math.round(Math.min(100, Math.max(0, percent)));
      const value = n == null ? '—' : `${n}%`;
      set(name, value, `${label} ${detail ?? value}`);
    };
    usage('cpu', t('CPU 占用'), sample?.cpuPercent);
    if (sample?.memoryTotal && sample.memoryUsed != null) {
      const gib = (bytes: number) => (bytes / 1024 ** 3).toFixed(1);
      usage('memory', t('内存占用'), sample.memoryUsed / sample.memoryTotal * 100,
        `${gib(sample.memoryUsed)} / ${gib(sample.memoryTotal)} GiB`);
    } else usage('memory', t('内存占用'));
    const disk = sample?.diskPercent;
    root.querySelector<HTMLElement>('[data-metric="disk"]')!.hidden = disk == null;
    if (disk != null) usage('disk', t('系统盘占用'), disk);
    const temp = sample?.cpuTemperatureC;
    root.querySelector<HTMLElement>('[data-metric="temperature"]')!.hidden = temp == null;
    if (temp != null) {
      set('temperature', `${Math.round(temp)} °C`, t('优先显示 CPU 封装温度，其次显示最高核心温度'));
    }
    const down = speed(sample?.downloadBps), up = speed(sample?.uploadBps);
    set('download', down, `${t('下载')} ${down}`);
    set('upload', up, `${t('上传')} ${up}`);
  }
}
