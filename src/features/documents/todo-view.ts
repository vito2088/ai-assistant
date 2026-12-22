import { t as tr, h, getLocale, escapeHtml as esc } from '../../shared/i18n';
import { markdownSummary } from './markdown';
import { svgIcon } from '../../shared/icons';
import { groupTodos, type TodoGrouping } from './todo-timeline';
import { todoImageStrip, type TodoImageDraft } from './todo-images';
import { filterTodosByTag, todoTagColorAttributes, todoTagFilter, todoTagPicker, type TodoTag, type TodoTagFilter } from './todo-tags';
import './todos.css';

export type Todo = { id: number; text: string; completed: boolean; createdAt: number; scheduledAt?: number | null; parentId?: number | null; imageIds?: number[]; tagIds?: number[] };
export const todoDateOptions = { none: '不显示', weekday: '星期', date: '简短日期' } as const;
const todoGroupingOptions: Record<TodoGrouping, string> = { none: '关闭', day: '按日', week: '按周', month: '按月' };
export type TodoDateDisplay = keyof typeof todoDateOptions;

type TodoComposer = { todoDraft: string; todoError: string; savingTodo: boolean; todoImages: readonly TodoImageDraft[]; pastingTodoImages: boolean; todoTags: readonly TodoTag[]; draftTagIds: readonly number[] };

export function todoForm({ todoDraft, todoError, savingTodo, todoImages, pastingTodoImages, todoTags, draftTagIds }: TodoComposer, createTag = true) {
  const createLabel = h('新增标签');
  const manageLabel = h('管理标签');
  const submit = `<button type="submit" class="primary small" ${savingTodo || pastingTodoImages ? 'disabled' : ''}>${svgIcon('add')}${savingTodo ? tr('添加中…') : tr('添加')}</button>`;
  return `<form id="todo-form" class="todo-composer">
    <div class="inline-form">
      <textarea id="todo-draft-text" name="text" rows="2" maxlength="200" placeholder="${h('写下事项或粘贴图片…')}" aria-label="${h('事项内容')}" ${savingTodo ? 'readonly' : ''}>${esc(todoDraft)}</textarea>
      ${submit}
    </div>
    ${createTag || todoTags.length ? `<div class="todo-tag-tools">
      ${todoTagPicker(todoTags, draftTagIds, savingTodo)}
      ${createTag ? `<div class="todo-tag-actions">
        <button type="button" class="subtle-link todo-tag-action" data-action="create-todo-tag" title="${createLabel}" aria-label="${createLabel}" ${savingTodo ? 'disabled' : ''}>${svgIcon('add')}<span>${createLabel}</span></button>
        ${todoTags.length ? `<button type="button" class="subtle-link todo-tag-action" data-action="manage-todo-tags" title="${manageLabel}" aria-label="${manageLabel}" ${savingTodo ? 'disabled' : ''}>${svgIcon('sliders')}<span>${manageLabel}</span></button>` : ''}
      </div>` : ''}
    </div>` : ''}
    ${pastingTodoImages ? `<p class="loading-state todo-image-hint" role="status">${h('正在添加图片…')}</p>` : ''}
    ${todoImageStrip(todoImages, savingTodo || pastingTodoImages)}
  </form>${todoError ? `<p class="form-error" role="alert">${esc(todoError)}</p>` : ''}`;
}

export function parseTodoDateDisplay(value: string | null): TodoDateDisplay {
  return value === 'weekday' || value === 'date' ? value : 'none';
}

export function todoDatePrefix(todoDateDisplay: TodoDateDisplay) {
  const locale = getLocale();
  const label = new Intl.DateTimeFormat(locale, todoDateDisplay === 'weekday'
    ? { weekday: 'short' }
    : { month: 'numeric', day: 'numeric' });
  const details = new Intl.DateTimeFormat(locale, { dateStyle: 'long', timeStyle: 'short' });
  const scheduledLabel = new Intl.DateTimeFormat(locale, { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' });
  return (timestamp: number, scheduled = false) => {
    if (!scheduled && todoDateDisplay === 'none') return '';
    const date = new Date(timestamp);
    if (!Number.isFinite(date.getTime())) return '';
    const title = scheduled ? h('事项时间：{0}', [details.format(date)]) : h('创建于 {0}', [details.format(date)]);
    return `<time class="todo-date" datetime="${date.toISOString()}" title="${title}">${esc((scheduled ? scheduledLabel : label).format(date))}</time>`;
  };
}

function todoRow(todo: Todo, datePrefix: ReturnType<typeof todoDatePrefix>, compact: boolean, tagsById: ReadonlyMap<number, TodoTag>, canAdd: boolean) {
  const label = markdownSummary(todo.text) || tr('图片事项');
  const imageCount = todo.imageIds?.length ?? 0;
  return `<div class="${compact ? 'compact-row' : 'todo-row'} ${todo.completed ? 'done' : ''}" data-todo-drop="${todo.id}">
    <button type="button" class="todo-drag-handle" data-todo-drag="${todo.id}" title="${h('拖到另一条事项上设为子事项，向左拖动提升一级')}" aria-label="${h('拖动事项调整层级')}" aria-keyshortcuts="ArrowLeft ArrowRight">${svgIcon('grip')}</button>
    <button class="check ${todo.completed ? 'checked' : ''}" data-action="toggle-todo" data-id="${todo.id}" aria-label="${todo.completed ? h('标记未完成') : h('标记完成')}">${todo.completed ? svgIcon('check') : ''}</button>
    <button type="button" class="todo-item-content" data-action="todo-details" data-id="${todo.id}" title="${h('事项详情')}">${datePrefix(todo.scheduledAt ?? todo.createdAt, todo.scheduledAt != null)}<span class="todo-text">${esc(label)}</span>${todo.tagIds?.length ? `<span class="todo-row-tags">${todo.tagIds.map(id => {
      const tag = tagsById.get(id);
      return tag ? `<span class="todo-tag" ${todoTagColorAttributes(tag.color)}">${esc(tag.name)}</span>` : '';
    }).join('')}</span>` : ''}</button>
    <div class="todo-row-actions">
      ${todo.parentId != null ? `<button type="button" class="row-menu" data-action="promote-todo" data-id="${todo.id}" title="${h('提升一级')}" aria-label="${h('提升一级')}">${svgIcon('arrow-left')}</button>` : ''}
      ${canAdd ? `<button type="button" class="row-menu" data-action="add-subtodo" data-id="${todo.id}" title="${h('添加子事项')}" aria-label="${h('为“{0}”添加子事项', [label])}">${svgIcon('add')}</button>` : ''}
      ${imageCount ? `<button type="button" class="todo-image-count" data-action="view-todo-images" data-id="${todo.id}" title="${h('查看 {0} 张图片', [imageCount])}" aria-label="${h('查看 {0} 张图片', [imageCount])}">${svgIcon('image')}${imageCount}</button>` : ''}<button type="button" class="row-menu" data-action="edit-todo" data-id="${todo.id}" title="${h('编辑事项')}" aria-label="${h('编辑事项“{0}”', [label])}">${svgIcon('edit')}</button><button type="button" class="row-menu" data-action="delete-todo" data-id="${todo.id}" title="${h('删除事项')}" aria-label="${h('删除事项：')}${esc(label)}">${svgIcon('trash')}</button></div>
  </div>`;
}

function todoTree(todos: readonly Todo[], datePrefix: ReturnType<typeof todoDatePrefix>, tags: readonly TodoTag[], allTodos: readonly Todo[], compact = false) {
  const byId = new Map(todos.map(todo => [todo.id, todo]));
  const hierarchy = todos === allTodos ? byId : new Map(allTodos.map(todo => [todo.id, todo]));
  const tagsById = new Map(tags.map(tag => [tag.id, tag]));
  const children = new Map<number, Todo[]>();
  const roots: Todo[] = [];
  const sorted = [...todos].sort((a, b) => Number(a.completed) - Number(b.completed)
    || (b.scheduledAt ?? b.createdAt) - (a.scheduledAt ?? a.createdAt) || b.id - a.id);
  for (const todo of sorted) {
    if (todo.parentId == null || !byId.has(todo.parentId)) {
      roots.push(todo);
    } else {
      const siblings = children.get(todo.parentId) ?? [];
      siblings.push(todo);
      children.set(todo.parentId, siblings);
    }
  }
  const row = (todo: Todo): string => {
    const descendants = children.get(todo.id);
    const canAdd = todo.parentId == null || hierarchy.get(todo.parentId)?.parentId == null;
    return `<div class="todo-tree-item">${todoRow(todo, datePrefix, compact, tagsById, canAdd)}${descendants?.length ? `<div class="todo-children">${descendants.map(row).join('')}</div>` : ''}</div>`;
  };
  return { roots, row };
}

export const todoRootDrop = () => `<div class="todo-root-drop" data-todo-drop="root">${h('拖到这里移至顶层')}</div>`;

export function compactTodoRows(todos: readonly Todo[], datePrefix: ReturnType<typeof todoDatePrefix>, tags: readonly TodoTag[], allTodos: readonly Todo[]) {
  const { roots, row } = todoTree(todos, datePrefix, tags, allTodos, true);
  return roots.map(row).join('');
}

function todoList(todos: readonly Todo[], todoDateDisplay: TodoDateDisplay, todoGrouping: TodoGrouping, tags: readonly TodoTag[], filtered: boolean, allTodos: readonly Todo[]) {
  const { roots, row } = todoTree(todos, todoDatePrefix(todoDateDisplay), tags, allTodos);
  if (todoGrouping === 'none' || !todos.length) {
    return `<div class="list scroll-area" data-scroll-key="todo-list">${roots.length ? roots.map(row).join('') : `<div class="empty"><div class="empty-icon">${svgIcon('check')}</div><strong>${h(filtered ? '没有符合标签筛选的事项' : '还没有事项')}</strong>${filtered ? '' : `<span>${h('在上方输入框写下第一件事')}</span>`}</div>`}</div>`;
  }
  const groups = groupTodos(roots, todoGrouping, getLocale());
  const caption = (label: string | null) => label === null ? h('日期未知') : esc(label);
  return `<div class="todo-list-layout">
    <nav class="todo-timeline scroll-area" data-scroll-key="todo-timeline-${todoGrouping}" aria-label="${h('事项时间轴')}"><ol>${groups.map(group => `<li><button type="button" data-action="todo-jump" data-group="${group.id}" aria-controls="todo-group-${group.id}">${caption(group.label)}</button></li>`).join('')}</ol></nav>
    <div class="list scroll-area" data-scroll-key="todo-groups-${todoGrouping}">${groups.map(group => `<section class="todo-group" id="todo-group-${group.id}" aria-labelledby="todo-date-${group.id}"><h2 id="todo-date-${group.id}" tabindex="-1">${caption(group.label)}</h2>${group.items.map(row).join('')}</section>`).join('')}</div>
  </div>`;
}

export function todoPage(todos: readonly Todo[], composer: TodoComposer, todoDateDisplay: TodoDateDisplay, todoGrouping: TodoGrouping, groupingDisabled: boolean, filter: TodoTagFilter) {
  const visibleTodos = filterTodosByTag(todos, filter);
  const remaining = visibleTodos.filter(todo => !todo.completed).length;
  const percent = visibleTodos.length ? Math.round(100 * (1 - remaining / visibleTodos.length)) : 0;
  const filtered = filter !== 'all';
  const compactLabel = h('紧凑列表');
  return `<section class="page-body">
    ${todoForm(composer)}
    <div class="summary todo-summary">
      <span class="todo-count"><i aria-hidden="true" style="--progress:${percent}%"></i>${remaining} ${h("项待完成")}</span>
      <div class="todo-list-controls">
        ${todoTagFilter(composer.todoTags, filter)}
        <label>${h('时间轴')} <select id="todo-grouping" ${groupingDisabled ? 'disabled' : ''}>${Object.entries(todoGroupingOptions).map(([value, label]) => `<option value="${value}" ${value === todoGrouping ? 'selected' : ''}>${h(label)}</option>`).join('')}</select></label>
        <button class="subtle-link" data-action="compact" title="${compactLabel}" aria-label="${compactLabel}">${svgIcon('expand')}<span>${compactLabel}</span></button>
      </div>
      ${todoRootDrop()}
    </div>
    ${todoList(visibleTodos, todoDateDisplay, todoGrouping, composer.todoTags, filtered, todos)}
  </section>`;
}
