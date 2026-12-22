import { isTauri } from '@tauri-apps/api/core';
import { h } from '../shared/i18n';
import './style.css';
import '../shared/loading.css';
import '../shared/context-menu';

if (isTauri()) {
  void import('./main');
} else {
  document.querySelector('#app')!.innerHTML = `
    <main class="shell empty">
      <strong>${h('请打开桌面小助手')}</strong>
      <p>${h('截图、录屏和一键灭屏需要桌面应用。')}</p>
    </main>`;
}
