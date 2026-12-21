import { h } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import './project-open-actions.css';

export function projectOpenActions(project: { id: number; editor: string | null }, terminal = false) {
  const action = (name: string, label: string, icon: Parameters<typeof svgIcon>[0]) =>
    `<button type="button" class="row-menu" data-action="${name}" data-id="${project.id}" title="${label}" aria-label="${label}">${svgIcon(icon)}</button>`;
  return action('open-project-folder', h('打开文件夹'), 'folder')
    + (terminal ? action('open-project-cmd', h('在终端打开 CMD'), 'term') : '')
    + action('open-project-editor', h('在内置编辑器中打开'), 'code')
    + (project.editor?.trim() ? action('open-configured-editor', h('用外部编辑器打开'), 'expand') : '');
}
