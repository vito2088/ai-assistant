import { invoke } from '@tauri-apps/api/core';
import { t as tr, h } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import type { Todo } from './todo-view';

export function openTodoEditor(app: HTMLElement, todo: Todo, onSaved: (id: number, text: string) => void) {
  if (app.querySelector('.todo-edit-dialog')) return;
  const dialog = document.createElement('dialog');
  dialog.className = 'todo-edit-dialog';
  dialog.setAttribute('aria-labelledby', 'todo-edit-title');
  dialog.innerHTML = `
    <div class="compact-dialog-heading"><strong id="todo-edit-title">${h('编辑待办')}</strong><button type="button" class="icon-button" data-close-editor aria-label="${h('关闭')}">${svgIcon('close')}</button></div>
    <form class="todo-edit-form">
      <label for="todo-edit-text">${h('待办内容')}</label>
      <textarea id="todo-edit-text" rows="3" maxlength="200" required autofocus aria-describedby="todo-edit-error"></textarea>
      <p class="form-error" id="todo-edit-error" role="alert" hidden></p>
      <div class="todo-edit-actions"><button type="button" class="text-button" data-close-editor>${h('取消')}</button><button type="submit" class="primary small">${h('保存修改')}</button></div>
    </form>`;
  const form = dialog.querySelector<HTMLFormElement>('form')!;
  const input = dialog.querySelector<HTMLTextAreaElement>('textarea')!;
  const error = dialog.querySelector<HTMLElement>('#todo-edit-error')!;
  const submit = form.querySelector<HTMLButtonElement>('button[type=submit]')!;
  let saving = false;
  input.value = todo.text;

  const close = () => { dialog.close(); dialog.remove(); };
  const restoreFocus = () => app.querySelector<HTMLButtonElement>(`[data-action="edit-todo"][data-id="${todo.id}"]`)?.focus({ preventScroll: true });
  const cancel = () => {
    if (saving) return;
    close();
    restoreFocus();
  };
  const setSaving = (active: boolean) => {
    saving = active;
    input.readOnly = active;
    dialog.querySelectorAll<HTMLButtonElement>('button').forEach(button => { button.disabled = active; });
    submit.textContent = active ? tr('保存中…') : tr('保存修改');
  };
  const showError = (message: string) => {
    error.textContent = message;
    error.hidden = false;
    input.focus();
  };
  dialog.querySelectorAll('[data-close-editor]').forEach(button => button.addEventListener('click', cancel));
  dialog.addEventListener('cancel', event => { event.preventDefault(); cancel(); });
  input.addEventListener('input', () => { error.hidden = true; });
  form.addEventListener('submit', async event => {
    event.preventDefault();
    event.stopPropagation();
    if (saving) return;
    if (!input.value.trim()) { showError(tr('请输入待办内容')); return; }
    error.hidden = true;
    setSaving(true);
    let text: string;
    try {
      text = await invoke<string>('update_todo', { id: todo.id, text: input.value });
    } catch (failure) {
      setSaving(false);
      showError(tr(failure instanceof Error ? failure.message : String(failure)));
      return;
    }
    close();
    onSaved(todo.id, text);
    restoreFocus();
  });
  app.append(dialog);
  dialog.showModal();
}
