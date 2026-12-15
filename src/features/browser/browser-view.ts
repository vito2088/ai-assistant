import { h } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';

export function browserView() {
  return `<aside class="workspace-secondary browser-side">
      <div data-bookmark-dock="sidebar"></div>
      <nav class="browser-tabs"></nav>
    </aside>
    <section class="browser-page">
      <form class="browser-toolbar" aria-label="${h('网页导航')}">
        <button type="button" data-browser="back" title="${h('后退')}" aria-label="${h('后退')}">${svgIcon('arrow-left')}</button>
        <button type="button" data-browser="forward" title="${h('前进')}" aria-label="${h('前进')}">${svgIcon('arrow-right')}</button>
        <button type="button" data-browser="reload" title="${h('刷新')}" aria-label="${h('刷新')}">${svgIcon('refresh')}</button>
        <div class="browser-address-field">
          <input id="browser-address" aria-label="${h('地址栏')}" placeholder="${h('输入网址或搜索词')}" role="combobox" aria-autocomplete="list" aria-controls="browser-suggestions" aria-expanded="false" autocomplete="off" spellcheck="false">
          <div id="browser-suggestions" role="listbox" aria-label="${h('历史记录')}" hidden></div>
        </div>
        <button type="submit" title="${h('前往')}" aria-label="${h('前往')}">${svgIcon('arrow-right')}</button>
        <button type="button" data-bookmarks="save" aria-haspopup="dialog" title="${h('保存书签')}" aria-label="${h('保存书签')}">${svgIcon('bookmark')}</button>
        <button type="button" data-bookmarks="open" aria-haspopup="dialog" title="${h('书签')}" aria-label="${h('书签')}">${svgIcon('list')}</button>
        <button type="button" data-history-open aria-haspopup="dialog" title="${h('历史记录')}" aria-label="${h('历史记录')}">${svgIcon('history')}</button>
        <div class="browser-progress" role="progressbar" aria-label="${h('正在加载网页…')}" aria-hidden="true"></div>
      </form>
      <div data-bookmark-dock="top"></div>
      <p class="browser-status" role="status" hidden></p>
      <div class="browser-viewport">
        <div class="browser-empty"><div class="browser-welcome">${svgIcon('globe')}<strong>${h('新标签页')}</strong><span>${h('在上方地址栏中输入网址或搜索词')}</span></div>
          <section class="browser-recent" hidden></section>
        </div>
      </div>
    </section>`;
}
