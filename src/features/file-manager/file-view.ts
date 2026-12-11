import { escapeHtml as esc, getLocale, h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import type { FileEntry } from './file-api';

export function fileManagerView() {
  return `<div class="files-heading"><h1>${h('文件管理')}</h1>
    <button type="button" data-files="system">${h('用系统打开当前文件夹')}</button>
  </div>
  <form class="files-address" aria-label="${h('文件夹路径')}">
    <button type="button" data-files="up" title="${h('上一级')}" aria-label="${h('上一级')}">${svgIcon('arrow-up')}</button>
    <button type="button" data-files="refresh" title="${h('刷新')}" aria-label="${h('刷新')}">${svgIcon('refresh')}</button>
    <input id="files-address" name="address" aria-label="${h('文件夹路径')}" placeholder="${h('输入绝对路径')}" autocomplete="off" spellcheck="false">
    <button type="submit">${h('前往')}</button>
    <button type="button" data-files="choose">${h('浏览')}</button>
  </form>
  <div class="files-toolbar">
    <input id="files-filter" type="search" name="filter" aria-label="${h('按名称筛选')}" placeholder="${h('按名称筛选')}">
    <button type="button" data-files="home">${h('用户目录')}</button>
    <button type="button" data-files="create">${svgIcon('add')}${h('新建文件夹')}</button>
  </div>
  <p class="files-status" role="status" hidden></p>
  <div class="files-list scroll-area"></div>`;
}

export function directoryRows(entries: FileEntry[], filter: string) {
  const locale = getLocale();
  const collator = new Intl.Collator(locale, { numeric: true, sensitivity: 'base' });
  const query = filter.trim().toLocaleLowerCase(locale);
  const rows = entries.map((entry, index) => ({ entry, index }))
    .filter(({ entry }) => entry.name.toLocaleLowerCase(locale).includes(query))
    .sort((a, b) => Number(b.entry.directory) - Number(a.entry.directory) || collator.compare(a.entry.name, b.entry.name));
  if (rows.length === 0) {
    return `<p class="files-empty">${h(entries.length ? '没有符合筛选条件的文件' : '此文件夹为空')}</p>`;
  }
  const dates = new Intl.DateTimeFormat(locale, { dateStyle: 'short', timeStyle: 'short' });
  const sizes = new Intl.NumberFormat(locale, { maximumFractionDigits: 1 });
  return `<table><thead><tr><th scope="col">${h('名称')}</th><th scope="col" class="files-size">${h('大小')}</th><th scope="col" class="files-date">${h('修改时间')}</th><th scope="col">${h('操作')}</th></tr></thead><tbody>
    ${rows.map(({ entry, index }) => {
      const name = esc(entry.name);
      const kind = entry.directory ? '文件夹' : '文件';
      const size = entry.size === null ? '–' : entry.size < 1024 ? `${sizes.format(entry.size)} B` : entry.size < 1048576
        ? `${sizes.format(entry.size / 1024)} KB` : `${sizes.format(entry.size / 1048576)} MB`;
      return `<tr data-file-index="${index}">
        <td><button type="button" class="files-entry" data-files="open" title="${name}" aria-label="${h('打开{0} {1}', [t(kind), entry.name])}">${svgIcon(entry.directory ? 'folder' : 'file')}<span>${name}</span></button></td>
        <td class="files-size">${size}</td><td class="files-date">${entry.modified === null ? '–' : dates.format(entry.modified)}</td>
        <td class="files-actions">${entry.directory ? `<button type="button" data-files="open-tab" title="${h('在新标签中打开')}" aria-label="${h('在新标签中打开')}">${svgIcon('expand')}</button>` : ''}
          <button type="button" data-files="rename" title="${h('重命名')}" aria-label="${h('重命名')}">${svgIcon('edit')}</button><button type="button" data-files="copy" title="${h('复制路径')}" aria-label="${h('复制路径')}">${svgIcon('copy')}</button></td>
      </tr>`;
    }).join('')}
  </tbody></table>`;
}
