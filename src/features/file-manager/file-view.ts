import { escapeHtml as esc, getLocale, h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import type { FileEntry } from './file-api';
import { fileActionButton } from './file-menu';
import { fileIcon } from './file-icons';
import { visibleEntries, type FileSort } from './directory-navigation';

export function fileManagerView() {
  return `<div class="files-heading"><h1>${h('文件管理')}</h1>
    <div class="files-heading-actions"><button type="button" data-files="favorite" hidden></button>
      <button type="button" data-files="system">${h('用系统打开当前文件夹')}</button></div>
  </div>
  <form class="files-address" aria-label="${h('文件夹路径')}">
    <button type="button" data-files="up" title="${h('上一级')}" aria-label="${h('上一级')}">${svgIcon('arrow-up')}</button>
    <button type="button" data-files="refresh" title="${h('刷新')}" aria-label="${h('刷新')}">${svgIcon('refresh')}</button>
    <select class="files-drive-select" aria-label="${h('切换驱动器')}"></select>
    <input id="files-address" name="address" aria-label="${h('文件夹路径')}" placeholder="${h('输入绝对路径')}" autocomplete="off" spellcheck="false">
    <button type="submit">${h('前往')}</button>
    <button type="button" data-files="choose">${h('浏览')}</button>
  </form>
  <div class="files-toolbar">
    <input id="files-filter" type="search" name="filter" aria-label="${h('按名称筛选')}" placeholder="${h('按名称筛选')}">
    <button type="button" data-files="computer" aria-pressed="false">${svgIcon('computer')}${h('此电脑')}</button>
    <button type="button" data-files="home">${h('用户目录')}</button>
    <button type="button" data-files="create">${svgIcon('add')}${h('新建文件夹')}</button>
    <button type="button" data-files="toggle-selection" aria-pressed="false" hidden>${svgIcon('check')}${h('多选')}</button>
    <button type="button" data-files="paste" hidden>${svgIcon('paste')}${h('粘贴')}</button>
  </div>
  <div class="files-selection-controls" hidden>
    <span aria-live="polite"></span>
    <button type="button" data-files="copy-entry">${svgIcon('copy')}${h('复制')}</button>
    <button type="button" data-files="cut-entry">${svgIcon('cut')}${h('剪切')}</button>
    <button type="button" data-files="rename-selection">${svgIcon('edit')}${h('重命名')}</button>
    <button type="button" data-files="delete">${h('移入回收站')}</button>
    <button type="button" data-files="clear-selection">${h('取消选择')}</button>
  </div>
  <p class="files-status" role="status" hidden></p>
  <div class="files-list scroll-area"></div>`;
}

export function fileSize(bytes: number | null, format: Intl.NumberFormat) {
  if (bytes === null) return '–';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let unit = 0;
  while (bytes >= 1024 && unit < units.length - 1) { bytes /= 1024; unit++; }
  return `${format.format(bytes)} ${units[unit]}`;
}

function sortableHeader(column: FileSort['column'], label: string, sort: FileSort, className = '') {
  const active = sort.column === column;
  return `<th scope="col" class="${className}"${active ? ` aria-sort="${sort.direction}"` : ''}><button type="button" data-files-sort="${column}">
    <span>${h(label)}</span>${active ? svgIcon(sort.direction === 'ascending' ? 'arrow-up' : 'arrow-down') : ''}
  </button></th>`;
}

export function directoryRows(entries: FileEntry[], filter: string, sort: FileSort) {
  const locale = getLocale();
  const rows = visibleEntries(entries, filter, sort);
  if (rows.length === 0) {
    return `<p class="files-empty">${h(entries.length ? '没有符合筛选条件的文件' : '此文件夹为空')}</p>`;
  }
  const dates = new Intl.DateTimeFormat(locale, { dateStyle: 'short', timeStyle: 'short' });
  const sizes = new Intl.NumberFormat(locale, { maximumFractionDigits: 1 });
  return `<table class="files-directory"><thead><tr><th scope="col" class="files-check"></th>
    ${sortableHeader('name', '名称', sort)}
    ${sortableHeader('size', '大小', sort, 'files-size')}
    ${sortableHeader('modified', '修改时间', sort, 'files-date')}
    <th scope="col" class="files-actions-column">${h('操作')}</th>
  </tr></thead><tbody>
    ${rows.map(({ entry, index }) => {
      const name = esc(entry.name);
      const kind = entry.directory ? '文件夹' : '文件';
      const size = fileSize(entry.size, sizes);
      return `<tr data-file-index="${index}">
        <td class="files-check"><input type="checkbox" data-file-select aria-label="${h('选择 {0}', [entry.name])}"></td>
        <td><button type="button" class="files-entry" data-files="open" title="${name}" aria-label="${h('打开{0} {1}', [t(kind), entry.name])}">${fileIcon(entry.name, entry.directory)}<span class="files-name-label">${name}</span></button></td>
        <td class="files-size">${size}</td><td class="files-date">${entry.modified === null ? '–' : dates.format(entry.modified)}</td>
        <td class="files-actions"><div class="files-row-actions">${entry.directory ? `<button type="button" data-files="open-tab" title="${h('在新标签中打开')}" aria-label="${h('在新标签中打开')}">${svgIcon('expand')}</button>` : ''}
          ${fileActionButton('copy-entry')}${fileActionButton('cut-entry')}
          <button type="button" data-files="rename" title="${h('重命名')}" aria-label="${h('重命名')}">${svgIcon('edit')}</button><button type="button" data-files="copy-path" title="${h('复制路径')}" aria-label="${h('复制路径')}">${svgIcon('path')}</button></div></td>
      </tr>`;
    }).join('')}
  </tbody></table>`;
}
