import { escapeHtml as esc, h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import { fileIcon } from './file-icons';
import type { DirectoryNavigation } from './directory-navigation';
import { visibleEntries } from './directory-navigation';
import { locationOptions } from './volume-view';

export type PickerMode = 'file' | 'folder' | 'save' | 'quick';

export function pickerLayout(title: string, mode: PickerMode, filename: string, filters: string[]) {
  return `<header><h2 id="local-file-picker-title">${esc(title)}</h2><button type="button" data-picker="cancel" class="icon-button" aria-label="${h('关闭')}">${svgIcon('close')}</button></header>
    <form class="picker-address">
      <button type="button" data-picker="up" title="${h('上一级')}" aria-label="${h('上一级')}">${svgIcon('arrow-up')}</button>
      <button type="button" data-picker="refresh" title="${h('刷新')}" aria-label="${h('刷新')}">${svgIcon('refresh')}</button>
      <input name="address" aria-label="${h('文件夹路径')}" placeholder="${h('此电脑')}" spellcheck="false" autocomplete="off">
      <button type="submit">${h('前往')}</button>
    </form>
    <div class="picker-content">
      <nav class="picker-places" aria-label="${h('打开位置')}"></nav>
      <div class="picker-files">
        <label class="picker-search"><input type="search" name="filter" placeholder="${h('按名称筛选')}" aria-label="${h('按名称筛选')}"></label>
        <div class="picker-list" aria-label="${h('文件列表')}"></div>
      </div>
    </div>
    <p class="picker-status" role="status" hidden></p>
    ${mode === 'save' ? `<label class="picker-name">${h('文件名')}<input name="filename" value="${esc(filename)}"></label>` : ''}
    ${filters.length ? `<label class="picker-name">${h('文件类型')}<select name="extension">${filters.map((label, index) => `<option value="${index}">${esc(label)}</option>`).join('')}</select></label>` : ''}
    <footer><div class="picker-system-actions">
      <button type="button" data-picker="native">${h('使用系统选择器')}</button>
      ${mode === 'quick' ? `<button type="button" data-picker="native-folder">${h('用系统选择文件夹')}</button>` : ''}
    </div><div class="picker-actions">
      <small class="picker-count" aria-live="polite"></small>
      <button type="button" data-picker="cancel">${h('取消')}</button>
      ${mode === 'quick' ? `<button type="button" data-picker="system">${h('用系统打开')}</button>
      <button type="button" data-picker="editor">${h('用内置编辑器打开')}</button>` : ''}
      <button type="button" data-picker="accept" class="primary">${h(mode === 'save' ? '保存' : mode === 'folder' ? '选择此文件夹' : '打开')}</button>
    </div></footer>`;
}

export function pickerPlaces(navigation: DirectoryNavigation) {
  return locationOptions(navigation.locations, true).map(({ path, label }) => {
    const selected = path ? navigation.directory?.path === path : navigation.onComputer;
    const icon = path === '' ? 'computer' : path === navigation.locations?.downloads ? 'folder' : 'drive';
    return `<button type="button" data-place="${esc(path)}" aria-current="${selected}" title="${esc(label)}">${svgIcon(icon)}<span>${esc(label)}</span></button>`;
  }).join('');
}

export function pickerRows(navigation: DirectoryNavigation, query: string, mode: PickerMode, multiple: boolean, accepts: (name: string) => boolean) {
  if (navigation.onComputer) {
    return (navigation.locations?.volumes ?? []).map(({ path, label }) =>
      `<button type="button" class="picker-row" data-place="${esc(path)}">${svgIcon('drive')}${esc(label ? `${label} (${path})` : path)}</button>`).join('')
      || `<p>${h('没有可用的驱动器')}</p>`;
  }
  const directory = navigation.directory;
  if (!directory) return '';
  const entries = visibleEntries(directory.entries, query).filter(({ entry }) => entry.directory || (mode !== 'folder' && accepts(entry.name)));
  return entries.map(({ entry, index }) => {
    const checked = multiple && ((mode === 'folder') === entry.directory);
    return `<div class="picker-list-row" data-row="${index}">
      ${checked ? `<input type="checkbox" data-pick-check="${index}" aria-label="${h('选择 {0}', [entry.name])}">` : ''}
      <button type="button" class="picker-row" data-pick-entry="${index}" title="${esc(entry.name)}">${fileIcon(entry.name, entry.directory)}<span>${esc(entry.name)}</span></button>
    </div>`;
  }).join('') || `<p>${esc(t(directory.entries.length ? '没有符合筛选条件的文件' : '此文件夹为空'))}</p>`;
}
