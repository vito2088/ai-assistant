import { Channel, invoke } from '@tauri-apps/api/core';
import { confirm } from '../../shared/app-dialog';
import { escapeHtml, h, t } from '../../shared/i18n';
import { robotMark } from '../../shared/icons';
import './about.css';

type UpdateResult = { latestVersion: string; available: boolean; downloadSize: number | null; manualInstall: boolean };
type Status = 'idle' | 'checking' | 'checked' | 'downloading' | 'ready' | 'confirming' | 'installing';
const releaseUrl = 'https://github.com/vito2088/ai-assistant/releases/latest';
const size = (bytes: number) => `${(bytes / 1048576).toFixed(1)} MiB`;

export class AboutSettings {
  private status: Status = 'idle';
  private result?: UpdateResult;
  private received = 0;
  private error: unknown;

  constructor(private readonly changed: () => void, private readonly beforeQuit: () => Promise<void>) {}

  private setStatus(status: Status, error?: unknown) {
    this.status = error === 'missing_package' ? 'idle' : status;
    this.error = error;
    this.changed();
  }

  private get busy() {
    return ['checking', 'downloading', 'confirming', 'installing'].includes(this.status);
  }

  async checkForUpdate() {
    if (this.busy) return;
    this.result = undefined;
    this.setStatus('checking');
    try {
      this.result = await invoke<UpdateResult>('check_for_update');
      this.setStatus('checked');
    } catch (code) {
      this.setStatus('idle', code || 'github_unavailable');
    }
  }

  async downloadUpdate() {
    const total = this.result?.downloadSize;
    if (this.status !== 'checked' || !total) return;
    this.received = 0;
    this.setStatus('downloading');
    try {
      const onProgress = new Channel<number>();
      onProgress.onmessage = bytes => {
        if (this.status !== 'downloading') return;
        this.received = Math.min(bytes, total);
        const progress = document.querySelector('.about-update-progress');
        if (progress) progress.innerHTML = this.progressView(total);
      };
      await invoke('download_update', { onProgress });
    } catch (code) {
      this.setStatus('checked', code || 'download_failed');
      return;
    }
    this.status = 'ready';
    await this.installUpdate();
  }

  async installUpdate() {
    if (this.status !== 'ready' || !this.result) return;
    this.setStatus('confirming');
    const message = this.result.manualInstall
      ? t('小助手将退出并打开安装包。请先保存工作，按系统提示完成安装后重新打开小助手。')
      : t('小助手将退出并安装更新，完成后自动重启。请先保存工作。');
    const accepted = await confirm(message, {
      title: t('已下载并校验 v{0}', [this.result.latestVersion]),
      okLabel: t('立即安装'), cancelLabel: t('稍后安装'), focusCancel: true,
    });
    if (!accepted) {
      this.setStatus('ready');
      return;
    }
    this.setStatus('installing');
    try {
      await this.beforeQuit();
      await invoke('install_update');
    } catch (code) {
      this.setStatus(code === 'invalid_package' ? 'checked' : 'ready', code || 'install_failed');
    }
  }

  private progressView(total: number) {
    const percent = Math.floor(this.received * 100 / total);
    return `<progress aria-label="${h('下载进度')}" max="${total}" value="${this.received}"></progress>
      <span>${percent}% · ${size(this.received)} / ${size(total)}</span>`;
  }

  private updateMessage() {
    if (this.error) {
      if (this.error === 'github_rate_limited') return h('GitHub 暂时限制了更新查询，请稍后重试。');
      if (this.error === 'invalid_release') return h('未找到可用的 GitHub 正式版本。');
      if (this.error === 'invalid_package') return h('更新包校验失败，请重新下载。');
      if (this.error === 'update_io') return h('无法读写更新包，请检查磁盘空间和权限。');
      if (this.error === 'missing_package') return h('更新信息已失效，请重新检查更新。');
      if (this.error === 'exit_failed') return h('暂时无法退出，请保存工作后重试。');
      if (this.error instanceof Error) return escapeHtml(this.error.message);
      if (this.status === 'ready') return h('无法启动安装程序，请重试或打开发布页手动安装。');
      if (this.status === 'checked') return h('下载失败，请检查网络后重试。');
      return h('暂时无法连接 GitHub，请稍后重试。');
    }
    if (this.status === 'checking') return h('正在检查更新…');
    if (this.status === 'installing') return h('正在安装…');
    if (!this.result) return '';
    const { latestVersion, available, downloadSize } = this.result;
    if (!available) return h('当前版本无需更新。');
    if (this.status === 'ready' || this.status === 'confirming') return h('已下载并校验 v{0}', [latestVersion]);
    if (this.status === 'downloading') return h('正在下载 v{0}…', [latestVersion]);
    return h('发现新版本 v{0}', [latestVersion]) + ' · ' + (downloadSize ? size(downloadSize) : h('请打开发布页手动下载。'));
  }

  private updateButton() {
    if (this.status === 'ready') return `<button type="button" class="open-button" data-action="install-app-update">${h('立即安装')}</button>`;
    if (this.status === 'checked' && this.result?.downloadSize) {
      return `<button type="button" class="open-button" data-action="download-app-update">${this.error ? h('重新下载') : h('下载更新')}</button>`;
    }
    return '';
  }

  view(appVersion: string) {
    const total = this.result?.downloadSize;
    return `<section class="settings-card about-settings" aria-labelledby="about-title">
      <strong id="about-title">${h('关于')}</strong>
      <div class="about-brand"><span class="brand-mark" aria-hidden="true">${robotMark()}</span><div><strong>${h('小助手')}</strong><p>${h('记录事项与笔记，管理项目和应用，随手截图、录屏与设置提醒。')}</p></div></div>
      <dl class="about-details">
        <div><dt>${h('版本号')}</dt><dd>${appVersion ? `v${escapeHtml(appVersion)}` : h('暂不可用')}</dd></div>
        <div><dt>${h('开源许可')}</dt><dd>AGPL-3.0</dd></div>
        <div><dt>${h('项目仓库')}</dt><dd><a class="about-repository" href="https://github.com/vito2088/ai-assistant" data-action="open-project-repository" title="GitHub · Star">vito2088/ai-assistant <span aria-hidden="true">↗</span></a></dd></div>
      </dl>
      <div class="about-update">
        <div class="about-update-actions">${this.updateButton()}<button type="button" class="open-button" data-action="check-app-updates" ${this.busy ? 'disabled' : ''}>${h('检查更新')}</button><a class="about-repository" href="${releaseUrl}" data-action="open-latest-release">${h('打开发布页')} <span aria-hidden="true">↗</span></a></div>
        <p role="status" class="${this.status === 'checking' || this.status === 'installing' ? 'loading-state' : ''}">${this.updateMessage()}</p>
        ${this.status === 'downloading' && total ? `<div class="about-update-progress">${this.progressView(total)}</div>` : ''}
      </div>
    </section>`;
  }
}
