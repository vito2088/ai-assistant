import { h, getLocale, escapeHtml as esc } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import { markdown } from './markdown';
import { todoImageStrip, loadTodoThumbnails, openTodoImages } from './todo-images';
import { todoTagColorAttributes, type TodoTag } from './todo-tags';
import type { Todo } from './todo-view';

export function openTodoDetails(app: HTMLElement, todo: Todo, tags: readonly TodoTag[]) {
  if (app.querySelector('.todo-details')) return;
  const dialog = document.createElement('dialog');
  const images = (todo.imageIds ?? []).map(id => ({ kind: 'existing' as const, id }));
  const date = new Intl.DateTimeFormat(getLocale(), { dateStyle: 'medium', timeStyle: 'short' });
  dialog.className = 'note-dialog todo-details';
  dialog.setAttribute('aria-labelledby', 'todo-detail-title');
  dialog.innerHTML = `<header class="note-dialog-heading"><h2 id="todo-detail-title">${h('事项详情')}</h2>
    <button type="button" class="icon-button" aria-label="${h('关闭')}">${svgIcon('close')}</button></header>
    <div class="note-details-content"><div class="todo-detail-meta">
      <strong>${h(todo.completed ? '已完成' : '待完成')}</strong>
      <span>${h('创建于 {0}', [date.format(todo.createdAt)])}</span>
      ${todo.scheduledAt != null ? `<span>${h('事项时间：{0}', [date.format(todo.scheduledAt)])}</span>` : ''}
      ${tags.filter(tag => todo.tagIds?.includes(tag.id)).map(tag => `<span class="todo-tag" ${todoTagColorAttributes(tag.color)}>${esc(tag.name)}</span>`).join('')}
    </div><div class="md-body">${markdown(todo.text)}</div>${todoImageStrip(images, false, false)}</div>`;
  dialog.querySelector('header button')!.addEventListener('click', () => dialog.close());
  dialog.querySelectorAll<HTMLButtonElement>('[data-preview-image]').forEach((button, index) => {
    button.onclick = () => openTodoImages(app, todo.id, images, index);
  });
  dialog.addEventListener('close', () => dialog.remove());
  app.append(dialog);
  dialog.showModal();
  loadTodoThumbnails(dialog, todo.id);
}
