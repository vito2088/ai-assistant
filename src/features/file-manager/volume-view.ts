import { escapeHtml as esc, getLocale, h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import { fileSize } from './file-view';
import type { FileLocations, Volume } from './file-api';

const kinds: Record<Volume['kind'], string> = {
  local: '本地磁盘', removable: '可移动磁盘', network: '网络驱动器',
  optical: '光盘驱动器', other: '驱动器', filesystem: '文件系统',
};

function volumeName(volume: Volume) {
  return `${volume.label?.trim() || t(kinds[volume.kind])} (${volume.path.replace(/\\$/, '')})`;
}

export function locationOptions(locations: FileLocations | null, includeDownloads = false) {
  const choices = (locations?.volumes ?? []).map(volume => ({ path: volume.path, label: volumeName(volume) }));
  if (includeDownloads && locations?.downloads) choices.unshift({ path: locations.downloads, label: t('下载') });
  return [{ path: '', label: t('此电脑') }, ...choices];
}

export function volumesView(volumes: readonly Volume[], filter: string) {
  const locale = getLocale();
  const sizes = new Intl.NumberFormat(locale, { maximumFractionDigits: 1 });
  const query = filter.trim().toLocaleLowerCase(locale);
  const matches = volumes.map((volume, index) => {
    const kind = t(kinds[volume.kind]);
    const label = volume.label?.trim() || '';
    return { volume, index, kind, label, name: volumeName(volume) };
  }).filter(({ name, kind }) => `${name} ${kind}`.toLocaleLowerCase(locale).includes(query));

  if (!matches.length) return `<p class="files-empty">${h(volumes.length ? '没有符合筛选条件的驱动器' : '没有可用的驱动器')}</p>`;
  return `<ul class="files-volumes" aria-label="${h('驱动器')}">${matches.map(({ volume, index, kind, label, name }) => `
    <li class="files-volume" data-file-index="${index}">
      <button type="button" class="files-volume-open" data-files="open" title="${esc(volume.path)}" aria-label="${h('打开{0} {1}', [kind, name])}">
        <span class="files-volume-icon">${svgIcon('drive')}</span><span class="files-volume-label"><strong>${esc(name)}</strong>
        ${volume.space ? `<progress aria-hidden="true" class="${volume.space.available < volume.space.total / 10 ? 'low' : ''}"
          value="${volume.space.total - volume.space.available}" max="${volume.space.total}"></progress>
          <small>${h('{0} 可用，共 {1}', [fileSize(volume.space.available, sizes), fileSize(volume.space.total, sizes)])}</small>`
          : label ? `<small>${esc(kind)}</small>` : ''}</span>
      </button>
      <button type="button" data-files="open-tab" title="${h('在新标签中打开')}" aria-label="${h('在新标签中打开')}">${svgIcon('expand')}</button>
    </li>`).join('')}</ul>`;
}
