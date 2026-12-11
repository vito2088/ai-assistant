import { h } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import './project-open-actions.css';

export function projectOpenActions(project: { id: number; editor: string | null }) {
  const configured = !!project.editor?.trim();
  const secondaryLabel = configured ? '用外部编辑器打开' : '配置外部编辑器';
  return `<button class="open-button" type="button" data-action="open-project-editor" data-id="${project.id}" title="${h('在内置编辑器中打开')}">${h('打开')}</button>
  <button class="open-button project-external-button" type="button" data-action="open-configured-editor" data-id="${project.id}" title="${h(secondaryLabel)}" aria-label="${h(secondaryLabel)}">
    ${svgIcon(configured ? 'expand' : 'edit')}<span>${h(configured ? '外部编辑器' : '配置编辑器')}</span>
  </button>`;
}
