import { escapeHtml as esc, getLocale, h } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import type { FileEntry } from './file-api';
import { fileIcon } from './file-icons';
import { fileType, pathSegments, visibleEntries, type FileSort } from './directory-navigation';

function tool(action: string, label: string, icon: Parameters<typeof svgIcon>[0], shortcut = '', showLabel = true) {
  const title = h(label) + (shortcut ? ' (' + shortcut + ')' : '');
  return `<button type="button" data-files="${action}" title="${title}" aria-label="${h(label)}">
    ${svgIcon(icon)}${showLabel ? `<span>${h(label)}</span>` : ''}</button>`;
}

export function breadcrumbs(path: string) {
  return tool('computer', '此电脑', 'computer', '', !path) + pathSegments(path).map(segment =>
    `<button type="button" data-files="crumb" data-path="${esc(segment.path)}" title="${esc(segment.path)}"><span>${esc(segment.label)}</span></button>`
  ).join('');
}

export function fileManagerView() {
  return `<div class="files-navigation"><form class="files-address" aria-label="${h('文件夹路径')}">
    <div class="files-nav">
      ${tool('back', '后退', 'arrow-left', 'Alt+←', false)}
      ${tool('forward', '前进', 'arrow-right', 'Alt+→', false)}
      ${tool('up', '上一级', 'arrow-up', 'Alt+↑', false)}
      ${tool('refresh', '刷新', 'refresh', 'F5', false)}
    </div>
    <div class="files-path">
      <div class="files-drive-picker"><select class="files-drive-select" title="${h('切换驱动器')}" aria-label="${h('切换驱动器')}"></select></div>
      <div class="files-crumbs"></div>
      <input id="files-address" name="address" aria-label="${h('文件夹路径')}" autocomplete="off" spellcheck="false" hidden>
      ${tool('copy-address', '复制当前路径', 'copy', '', false)}
      ${tool('edit-address', '编辑路径', 'edit', 'Ctrl+L', false)}
      <button type="submit" title="${h('前往')}" aria-label="${h('前往')}" hidden>${svgIcon('arrow-right')}</button>
    </div>
  </form>
    <label class="files-search">${svgIcon('search')}<input id="files-filter" type="search" name="filter" aria-label="${h('按名称筛选')}" placeholder="${h('按名称筛选')}"></label>
  </div>
  <div class="files-toolbar">
    <div class="files-commands">
      ${tool('create', '新建文件夹', 'add', 'Ctrl+Shift+N')}
      ${tool('create-file', '新建文件', 'file')}
      <i></i>
      ${tool('cut-entry', '剪切', 'cut', 'Ctrl+X')}
      ${tool('copy-entry', '复制', 'copy', 'Ctrl+C')}
      ${tool('paste', '粘贴', 'paste', 'Ctrl+V')}
      ${tool('rename-selection', '重命名', 'edit', 'F2')}
      ${tool('delete', '删除', 'trash', 'Delete')}
      <i></i>
      ${tool('toggle-selection', '多选', 'check')}
    </div>
    <div class="files-places">
      ${tool('home', '用户目录', 'folder')}
      ${tool('choose', '浏览', 'path')}
      <button type="button" data-files="favorite" hidden></button>
      ${tool('system', '用系统打开当前文件夹', 'expand', '', false)}
    </div>
  </div>
  <p class="files-status" role="status" hidden></p>
  <div class="files-list scroll-area"></div>
  <footer class="files-summary">
    <span aria-live="polite"></span>
    <button type="button" data-files="clear-selection" hidden>${h('取消选择')}</button>
    <small>${h('双击打开，右键查看更多操作')}</small>
  </footer>`;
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
  return `<table class="files-directory"><thead><tr>
    <th scope="col" class="files-check"><input type="checkbox" data-file-all aria-label="${h('全选')}" title="${h('全选')} (Ctrl+A)"></th>
    ${sortableHeader('name', '名称', sort)}
    ${sortableHeader('modified', '修改时间', sort, 'files-date')}
    ${sortableHeader('type', '文件类型', sort, 'files-type')}
    ${sortableHeader('size', '大小', sort, 'files-size')}
    <th scope="col" class="files-actions-column" aria-label="${h('操作')}"></th>
  </tr></thead><tbody>
    ${rows.map(({ entry, index }) => {
      const name = esc(entry.name);
      const type = esc(fileType(entry));
      return `<tr data-file-index="${index}">
        <td class="files-check"><input type="checkbox" data-file-select aria-label="${h('选择 {0}', [entry.name])}"></td>
        <td title="${name}"><div class="files-entry">${fileIcon(entry.name, entry.directory)}<span class="files-name-label">${name}</span></div></td>
        <td class="files-date">${entry.modified === null ? '–' : dates.format(entry.modified)}</td>
        <td class="files-type" title="${type}">${type}</td>
        <td class="files-size">${entry.directory ? '' : fileSize(entry.size, sizes)}</td>
        <td class="files-actions"><button type="button" data-files="more" aria-haspopup="menu" title="${h('更多操作')}" aria-label="${h('{0}的更多操作', [entry.name])}">${svgIcon('more')}</button></td>
      </tr>`;
    }).join('')}
  </tbody></table>`;
}
