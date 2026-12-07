import { invoke } from '@tauri-apps/api/core';
import { escapeHtml, h } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import './about.css';

type UpdateResult = { latestVersion: string; available: boolean };
type CheckState = { status: 'idle' | 'checking' } | { status: 'complete'; result: UpdateResult } | { status: 'error'; code: unknown };
const releaseUrl = 'https://github.com/vito2088/ai-assistant/releases/latest';

export class AboutSettings {
  private state: CheckState = { status: 'idle' };

  constructor(private readonly changed: () => void) {}

  async checkForUpdate() {
    if (this.state.status === 'checking') return;
    this.state = { status: 'checking' };
    this.changed();
    try {
      this.state = { status: 'complete', result: await invoke<UpdateResult>('check_for_update') };
    } catch (code) {
      this.state = { status: 'error', code };
    } finally {
      this.changed();
    }
  }

  private updateMessage() {
    const state = this.state;
    if (state.status === 'checking') return h('正在检查更新…');
    if (state.status === 'complete') {
      return state.result.available ? h('发现新版本 v{0}', [state.result.latestVersion]) : h('当前版本无需更新。');
    }
    if (state.status === 'error') {
      if (state.code === 'github_rate_limited') return h('GitHub 暂时限制了更新查询，请稍后重试。');
      if (state.code === 'invalid_release') return h('未找到可用的 GitHub 正式版本。');
      return h('暂时无法连接 GitHub，请稍后重试。');
    }
    return '';
  }

  view(appVersion: string) {
    const checking = this.state.status === 'checking';
    return `<section class="settings-card about-settings" aria-labelledby="about-title">
      <strong id="about-title">${h('关于')}</strong>
      <div class="about-brand"><span class="brand-mark" aria-hidden="true">${svgIcon('sparkle')}</span><div><strong>${h('小助手')}</strong><p>${h('记录待办与速记，管理项目和应用，随手截图、录屏与设置提醒。')}</p></div></div>
      <dl class="about-details">
        <div><dt>${h('版本号')}</dt><dd>${appVersion ? `v${escapeHtml(appVersion)}` : h('暂不可用')}</dd></div>
        <div><dt>${h('开源许可')}</dt><dd>AGPL-3.0</dd></div>
        <div><dt>${h('项目仓库')}</dt><dd><a class="about-repository" href="https://github.com/vito2088/ai-assistant" data-action="open-project-repository" title="GitHub · Star">vito2088/ai-assistant <span aria-hidden="true">↗</span></a></dd></div>
      </dl>
      <div class="about-update">
        <div class="about-update-actions"><button type="button" class="open-button" data-action="check-app-updates" ${checking ? 'disabled' : ''}>${h('检查更新')}</button><a class="about-repository" href="${releaseUrl}" data-action="open-latest-release">${h('打开发布页')} <span aria-hidden="true">↗</span></a></div>
        <p role="status">${this.updateMessage()}</p>
      </div>
    </section>`;
  }
}
