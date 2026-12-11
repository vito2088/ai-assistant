import { h } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';

export function browserView() {
  return `<nav class="workspace-secondary"></nav>
    <section class="browser-page">
      <form class="browser-toolbar" aria-label="${h('网页导航')}">
        <button type="button" data-browser="back" title="${h('后退')}" aria-label="${h('后退')}">${svgIcon('arrow-left')}</button>
        <button type="button" data-browser="forward" title="${h('前进')}" aria-label="${h('前进')}">${svgIcon('arrow-right')}</button>
        <button type="button" data-browser="reload" title="${h('刷新')}" aria-label="${h('刷新')}">${svgIcon('refresh')}</button>
        <input id="browser-address" aria-label="${h('地址栏')}" placeholder="${h('输入网址或搜索词')}" autocomplete="off" spellcheck="false">
        <button type="submit" title="${h('前往')}" aria-label="${h('前往')}">${svgIcon('arrow-right')}</button>
      </form>
      <p class="browser-status" role="status" hidden></p>
      <div class="browser-viewport">
        <div class="browser-empty">${svgIcon('globe')}<strong>${h('新标签页')}</strong><span>${h('在上方地址栏中输入网址或搜索词')}</span></div>
      </div>
    </section>`;
}
