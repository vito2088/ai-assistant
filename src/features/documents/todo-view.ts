import { t as tr, h, getLocale, escapeHtml as esc } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import { groupTodos, type TodoGrouping } from './todo-timeline';
import { todoImageStrip, type TodoImageDraft } from './todo-images';
import './todos.css';

export type Todo = { id: number; text: string; completed: boolean; createdAt: number; imageIds?: number[] };
export const todoDateOptions = { none: '不显示', weekday: '星期', date: '简短日期' } as const;
const todoGroupingOptions: Record<TodoGrouping, string> = { none: '关闭', day: '按日', week: '按周', month: '按月' };
export type TodoDateDisplay = keyof typeof todoDateOptions;

type TodoComposer = { todoDraft: string; todoError: string; savingTodo: boolean; todoImages: readonly TodoImageDraft[]; pastingTodoImages: boolean };

export function todoForm({ todoDraft, todoError, savingTodo, todoImages, pastingTodoImages }: TodoComposer) {
  return `<form id="todo-form" class="todo-composer">
    <div class="inline-form">
      <input id="todo-draft-text" name="text" maxlength="200" autocomplete="off" placeholder="${h('写下待办或粘贴图片…')}" aria-label="${h('待办内容')}" value="${esc(todoDraft)}" ${savingTodo ? 'readonly' : ''} />
      <button type="submit" class="primary small" ${savingTodo || pastingTodoImages ? 'disabled' : ''}>${savingTodo ? tr('添加中…') : tr('添加')}</button>
    </div>
    ${pastingTodoImages ? `<p class="todo-image-hint" role="status">${h('正在添加图片…')}</p>` : ''}
    ${todoImageStrip(todoImages, savingTodo || pastingTodoImages)}
  </form>${todoError ? `<p class="form-error" role="alert">${esc(todoError)}</p>` : ''}`;
}

export function parseTodoDateDisplay(value: string | null): TodoDateDisplay {
  return value === 'weekday' || value === 'date' ? value : 'none';
}

export function todoDatePrefix(todoDateDisplay: TodoDateDisplay): (timestamp: number) => string {
  if (todoDateDisplay === 'none') return () => '';
  const locale = getLocale();
  const label = new Intl.DateTimeFormat(locale, todoDateDisplay === 'weekday'
    ? { weekday: 'short' }
    : { month: 'numeric', day: 'numeric' });
  const details = new Intl.DateTimeFormat(locale, { dateStyle: 'long', timeStyle: 'short' });
  return timestamp => {
    const date = new Date(timestamp);
    if (!Number.isFinite(date.getTime())) return '';
    return `<time class="todo-date" datetime="${date.toISOString()}" title="${h('创建于 {0}', [details.format(date)])}">${esc(label.format(date))}</time>`;
  };
}

export function todoRow(todo: Todo, datePrefix: (timestamp: number) => string, compact = false) {
  const label = todo.text || tr('图片待办');
  const imageCount = todo.imageIds?.length ?? 0;
  return `<div class="${compact ? 'compact-row' : 'todo-row'} ${todo.completed ? 'done' : ''}">
    <button class="check ${todo.completed ? 'checked' : ''}" data-action="toggle-todo" data-id="${todo.id}" aria-label="${todo.completed ? h('标记未完成') : h('标记完成')}">${todo.completed ? svgIcon('check') : ''}</button>
    ${datePrefix(todo.createdAt)}<span class="todo-text" title="${esc(label)}">${esc(label)}</span>
    <div class="todo-row-actions">${imageCount ? `<button type="button" class="todo-image-count" data-action="view-todo-images" data-id="${todo.id}" title="${h('查看 {0} 张图片', [imageCount])}" aria-label="${h('查看 {0} 张图片', [imageCount])}">${svgIcon('image')}${imageCount}</button>` : ''}<button type="button" class="row-menu" data-action="edit-todo" data-id="${todo.id}" title="${h('编辑待办')}" aria-label="${h('编辑待办“{0}”', [label])}">${svgIcon('edit')}</button><button type="button" class="row-menu" data-action="delete-todo" data-id="${todo.id}" title="${h('删除待办')}" aria-label="${h('删除待办：')}${esc(label)}">${svgIcon('close')}</button></div>
  </div>`;
}

function todoList(todos: readonly Todo[], todoDateDisplay: TodoDateDisplay, todoGrouping: TodoGrouping) {
  const datePrefix = todoDatePrefix(todoDateDisplay);
  const row = (todo: Todo) => todoRow(todo, datePrefix);
  if (todoGrouping === 'none' || !todos.length) {
    return `<div class="list scroll-area" data-scroll-key="todo-list">${todos.length ? todos.map(row).join('') : `<div class="empty"><div class="empty-icon">✓</div><strong>${h("还没有待办")}</strong><span>${h("在上方输入框写下第一件事")}</span></div>`}</div>`;
  }
  const groups = groupTodos(todos, todoGrouping, getLocale());
  const caption = (label: string | null) => label === null ? h('日期未知') : esc(label);
  return `<div class="todo-list-layout">
    <nav class="todo-timeline scroll-area" data-scroll-key="todo-timeline-${todoGrouping}" aria-label="${h('待办时间轴')}"><ol>${groups.map(group => `<li><button type="button" data-action="todo-jump" data-group="${group.id}" aria-controls="todo-group-${group.id}">${caption(group.label)}</button></li>`).join('')}</ol></nav>
    <div class="list scroll-area" data-scroll-key="todo-groups-${todoGrouping}">${groups.map(group => `<section class="todo-group" id="todo-group-${group.id}" aria-labelledby="todo-date-${group.id}"><h2 id="todo-date-${group.id}" tabindex="-1">${caption(group.label)}</h2>${group.items.map(row).join('')}</section>`).join('')}</div>
  </div>`;
}

export function todoPage(todos: readonly Todo[], composer: TodoComposer, todoDateDisplay: TodoDateDisplay, todoGrouping: TodoGrouping, groupingDisabled: boolean) {
  return `<section class="page-body">
    ${todoForm(composer)}
    <div class="summary todo-summary"><span>${todos.filter(t => !t.completed).length} ${h("项待完成")}</span><div class="todo-list-controls"><label>${h('时间轴')} <select id="todo-grouping" ${groupingDisabled ? 'disabled' : ''}>${Object.entries(todoGroupingOptions).map(([value, label]) => `<option value="${value}" ${value === todoGrouping ? 'selected' : ''}>${h(label)}</option>`).join('')}</select></label><button class="subtle-link" data-action="compact">${h("紧凑列表 ↗")}</button></div></div>
    ${todoList(todos, todoDateDisplay, todoGrouping)}
  </section>`;
}
