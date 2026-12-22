import { invoke } from '@tauri-apps/api/core';
import { escapeHtml as esc, h, t } from '../../shared/i18n';
import { confirm as confirmDialog } from '../../shared/app-dialog';
import { svgIcon } from '../../shared/icons';
import type { Todo } from './todo-view';

const tagColors = {
  purple: '紫色',
  blue: '蓝色',
  green: '绿色',
  orange: '橙色',
  red: '红色',
  gray: '灰色',
} as const;

export type TodoTag = { id: number; name: string; color: string };
export type TodoTagFilter = 'all' | 'untagged' | number;

const isCustomTagColor = (color: string) => color.length === 7 && /^#[0-9a-f]{6}$/i.test(color);
const defaultTagPickerColor = '#7464b5';

export function todoTagColorAttributes(color = 'purple') {
  if (!isCustomTagColor(color)) return `data-tag-color="${Object.hasOwn(tagColors, color) ? color : 'purple'}"`;
  const [red, green, blue] = [1, 3, 5].map(offset => {
    const channel = parseInt(color.slice(offset, offset + 2), 16) / 255;
    return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
  });
  const luminance = red * 0.2126 + green * 0.7152 + blue * 0.0722;
  const ink = luminance > 0.179 ? '#000' : '#fff';
  return `data-tag-color="custom" style="--tag-bg:${color};--tag-accent:${color};--tag-ink:${ink}"`;
}

export function filterTodosByTag(todos: readonly Todo[], filter: TodoTagFilter) {
  if (filter === 'all') return todos;
  return todos.filter(({ tagIds }) => filter === 'untagged' ? !tagIds?.length : tagIds?.includes(filter));
}

export function todoTagFilter(tags: readonly TodoTag[], filter: TodoTagFilter) {
  return tags.length ? `<label class="todo-tag-filter" title="${h('按标签筛选')}">${svgIcon('tag')}<span>${h('按标签筛选')}</span><select id="todo-tag-filter" aria-label="${h('按标签筛选')}">
    <button type="button"><selectedcontent></selectedcontent></button>
    <option value="all" ${filter === 'all' ? 'selected' : ''}>${h('全部事项')}</option>
    <option value="untagged" ${filter === 'untagged' ? 'selected' : ''}>${h('无标签')}</option>
    ${tags.map(tag => `<option value="${tag.id}" ${filter === tag.id ? 'selected' : ''}>${esc(tag.name)}</option>`).join('')}
  </select></label>` : '';
}

const tagSummary = (count: number) => count ? t('标签（已选 {0}）', [count]) : t('选择标签');

export function todoTagPicker(tags: readonly TodoTag[], selected: readonly number[], disabled = false) {
  return tags.length ? `<details class="todo-tag-picker" open>
    <summary>${svgIcon('tag')}<span data-todo-tag-summary>${esc(tagSummary(selected.length))}</span></summary>
    <div class="todo-tag-options" role="group" aria-label="${h('选择标签')}">
      ${tags.map(tag => `<label class="todo-tag" ${todoTagColorAttributes(tag.color)}><input type="checkbox" name="todo-tag" value="${tag.id}" ${selected.includes(tag.id) ? 'checked' : ''} ${disabled ? 'disabled' : ''}><span class="todo-tag-mark" aria-hidden="true">${svgIcon('check')}</span>${esc(tag.name)}</label>`).join('')}
    </div>
  </details>` : '';
}

export function readTodoTags(form: HTMLFormElement) {
  return Array.from(form.querySelectorAll<HTMLInputElement>('input[name="todo-tag"]'))
    .filter(input => input.checked).map(input => Number(input.value));
}

export function updateTodoTagSummary(form: HTMLFormElement, selected: readonly number[]) {
  const summary = form.querySelector('[data-todo-tag-summary]');
  if (summary) summary.textContent = tagSummary(selected.length);
}

type TodoTagManagement = { tags: readonly TodoTag[]; onDeleted: (id: number) => void };

export function openTodoTagEditor(app: HTMLElement, onSaved: (tag: TodoTag) => void, restoreFocus: () => void, management?: TodoTagManagement) {
  if (app.querySelector('.todo-tag-dialog')) return;
  const tags = management?.tags ?? [];
  let selectedColor = tags[0]?.color ?? 'purple';
  const dialog = document.createElement('dialog');
  dialog.className = 'todo-tag-dialog';
  dialog.setAttribute('aria-labelledby', 'todo-tag-title');
  dialog.innerHTML = `
    <div class="compact-dialog-heading"><strong id="todo-tag-title">${h(management ? '管理标签' : '新增标签')}</strong></div>
    <form class="todo-tag-form">
      ${management ? `<div class="todo-tag-options tag-management" role="group" aria-label="${h('选择标签')}">
        ${tags.map((tag, index) => `<button type="button" class="todo-tag" data-edit-tag="${tag.id}" ${todoTagColorAttributes(tag.color)} aria-pressed="${index === 0}">${esc(tag.name)}</button>`).join('')}
      </div>` : ''}
      <label for="todo-tag-name">${h('标签名称')}</label>
      <input id="todo-tag-name" type="text" value="${esc(tags[0]?.name ?? '')}" required maxlength="24" autofocus aria-describedby="todo-tag-error">
      <fieldset class="todo-tag-colors">
        <legend>${h('标签颜色')}</legend>
        ${Object.entries(tagColors).map(([color, label]) => `<label class="todo-tag-color-option" data-tag-color="${color}" title="${h(label)}">
          <input type="radio" name="todo-tag-color" value="${color}" aria-label="${h(label)}" ${color === selectedColor ? 'checked' : ''}>
          <span aria-hidden="true"></span>
        </label>`).join('')}
        <label class="todo-tag-custom-color">
          <input type="color" value="${isCustomTagColor(selectedColor) ? selectedColor : defaultTagPickerColor}">
          ${h('自定义颜色')}
        </label>
      </fieldset>
      <p id="todo-tag-error" class="form-error" role="alert" hidden></p>
      <div class="todo-edit-actions">
        ${management ? `<button type="button" class="danger-link todo-tag-delete" data-delete-tag>${h('删除标签')}</button>` : ''}
        <button type="button" class="text-button" data-cancel-tag>${h('取消')}</button>
        <button type="submit" class="primary small">${h(management ? '保存' : '添加')}</button>
      </div>
    </form>`;
  const form = dialog.querySelector<HTMLFormElement>('form')!;
  const name = form.querySelector<HTMLInputElement>('#todo-tag-name')!;
  const choices = form.querySelectorAll<HTMLButtonElement>('[data-edit-tag]');
  let current = tags[0];
  const colors = Array.from(form.querySelectorAll<HTMLInputElement>('input[type="radio"]'));
  const custom = form.querySelector<HTMLInputElement>('input[type="color"]')!;
  const customLabel = custom.closest('label')!;
  const error = dialog.querySelector<HTMLElement>('.form-error')!;
  const cancel = form.querySelector<HTMLButtonElement>('[data-cancel-tag]')!;
  const remove = form.querySelector<HTMLButtonElement>('[data-delete-tag]');
  const submit = form.querySelector<HTMLButtonElement>('button[type=submit]')!;
  const close = () => { dialog.close(); dialog.remove(); };
  const dismiss = () => {
    if (submit.disabled) return;
    close();
    restoreFocus();
  };
  cancel.addEventListener('click', dismiss);
  dialog.addEventListener('cancel', event => { event.preventDefault(); dismiss(); });
  form.addEventListener('input', () => { error.hidden = true; });
  const selectColor = (color: string) => {
    selectedColor = color;
    for (const option of colors) option.checked = option.value === color;
    const isCustom = isCustomTagColor(color);
    if (isCustom && custom.value !== color) custom.value = color;
    customLabel.toggleAttribute('data-selected', isCustom);
  };
  customLabel.toggleAttribute('data-selected', isCustomTagColor(selectedColor));
  for (const option of colors) option.addEventListener('change', () => { if (option.checked) selectColor(option.value); });
  custom.addEventListener('input', () => selectColor(custom.value));
  custom.addEventListener('change', () => selectColor(custom.value));
  choices.forEach((button, index) => button.addEventListener('click', () => {
    const tag = tags[index];
    if (tag === current) return;
    current = tag;
    choices.forEach(choice => choice.setAttribute('aria-pressed', String(choice === button)));
    name.value = tag.name;
    custom.value = defaultTagPickerColor;
    selectColor(tag.color);
    error.hidden = true;
    name.select();
  }));
  const setSaving = (saving: boolean) => {
    submit.disabled = cancel.disabled = saving;
    name.readOnly = custom.disabled = saving;
    choices.forEach(button => { button.disabled = saving; });
    if (remove) remove.disabled = saving;
    for (const option of colors) option.disabled = saving;
  };
  const showError = (failure: unknown, focus: HTMLElement) => {
    error.textContent = t(failure instanceof Error ? failure.message : String(failure));
    error.hidden = false;
    setSaving(false);
    focus.focus();
  };
  remove?.addEventListener('click', async () => {
    const tag = current;
    if (!management || !tag || submit.disabled) return;
    error.hidden = true;
    setSaving(true);
    if (!await confirmDialog(t('删除标签“{0}”？使用该标签的事项会保留。', [tag.name]), {
      title: t('删除标签'), okLabel: t('删除'), destructive: true,
    })) {
      setSaving(false);
      remove.focus();
      return;
    }
    try {
      await invoke('delete_todo_tag', { id: tag.id });
    } catch (failure) {
      showError(failure, remove);
      return;
    }
    close();
    management.onDeleted(tag.id);
    restoreFocus();
  });
  form.addEventListener('submit', async event => {
    event.preventDefault();
    event.stopPropagation();
    if (submit.disabled) return;
    error.hidden = true;
    setSaving(true);
    let tag: TodoTag;
    try {
      tag = current
        ? await invoke<TodoTag>('update_todo_tag', { id: current.id, name: name.value, color: selectedColor })
        : await invoke<TodoTag>('create_todo_tag', { name: name.value, color: selectedColor });
    } catch (failure) {
      showError(failure, name);
      return;
    }
    close();
    onSaved(tag);
    restoreFocus();
  });
  app.append(dialog);
  dialog.showModal();
}
