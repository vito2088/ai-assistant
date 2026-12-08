import { invoke } from '@tauri-apps/api/core';
import { t as tr, h } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import type { Todo } from './todo-view';
import { loadTodoThumbnails, pastedImages, prepareTodoImages, releaseTodoImages, todoImagePayload, todoImageStrip, type TodoImageDraft } from './todo-images';

export function openTodoEditor(app: HTMLElement, todo: Todo, onSaved: (todo: Todo) => void) {
  if (app.querySelector('.todo-edit-dialog')) return;
  const dialog = document.createElement('dialog');
  dialog.className = 'todo-edit-dialog';
  dialog.setAttribute('aria-labelledby', 'todo-edit-title');
  dialog.innerHTML = `
    <div class="compact-dialog-heading"><strong id="todo-edit-title">${h('编辑待办')}</strong><button type="button" class="icon-button" data-close-editor aria-label="${h('关闭')}">${svgIcon('close')}</button></div>
    <form class="todo-edit-form">
      <label for="todo-edit-text">${h('待办内容')}</label>
      <textarea id="todo-edit-text" rows="3" maxlength="200" autofocus aria-describedby="todo-edit-hint todo-edit-error"></textarea>
      <p id="todo-edit-hint" class="todo-image-hint">${h('在输入框中粘贴剪贴板图片')}</p>
      <div data-editor-images></div>
      <p class="form-error" id="todo-edit-error" role="alert" hidden></p>
      <div class="todo-edit-actions"><button type="button" class="text-button" data-close-editor>${h('取消')}</button><button type="submit" class="primary small">${h('保存修改')}</button></div>
    </form>`;
  const form = dialog.querySelector<HTMLFormElement>('form')!;
  const input = dialog.querySelector<HTMLTextAreaElement>('textarea')!;
  const error = dialog.querySelector<HTMLElement>('#todo-edit-error')!;
  const submit = form.querySelector<HTMLButtonElement>('button[type=submit]')!;
  const imageStrip = form.querySelector<HTMLElement>('[data-editor-images]')!;
  const hint = form.querySelector<HTMLElement>('#todo-edit-hint')!;
  let images: TodoImageDraft[] = (todo.imageIds ?? []).map(id => ({ kind: 'existing', id }));
  let saving = false;
  let pasting = false;
  input.value = todo.text;

  const close = () => { releaseTodoImages(images); dialog.close(); dialog.remove(); };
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
  const renderImages = () => {
    imageStrip.innerHTML = todoImageStrip(images, pasting);
    loadTodoThumbnails(imageStrip, todo.id);
  };
  const showError = (message: string) => {
    error.textContent = message;
    error.hidden = false;
    input.focus();
  };
  dialog.querySelectorAll('[data-close-editor]').forEach(button => button.addEventListener('click', cancel));
  dialog.addEventListener('cancel', event => { event.preventDefault(); cancel(); });
  input.addEventListener('input', () => { error.hidden = true; });
  imageStrip.addEventListener('click', event => {
    const button = (event.target as HTMLElement).closest<HTMLButtonElement>('[data-remove-todo-image]');
    if (!button || saving || pasting) return;
    const index = Number(button.dataset.removeTodoImage);
    if (!images[index]) return;
    releaseTodoImages([images[index]]);
    images = images.filter((_, position) => position !== index);
    renderImages();
    input.focus({ preventScroll: true });
  });
  form.addEventListener('paste', async event => {
    const files = pastedImages(event);
    if (!files.length) return;
    event.preventDefault();
    if (saving || pasting) return;
    error.hidden = true;
    pasting = true;
    submit.disabled = true;
    hint.textContent = tr('正在添加图片…');
    try {
      const additions = await prepareTodoImages(files, images);
      if (dialog.isConnected) images = [...images, ...additions];
      else releaseTodoImages(additions);
    } catch (failure) {
      if (dialog.isConnected) showError(tr(failure instanceof Error ? failure.message : String(failure)));
    } finally {
      pasting = false;
      if (dialog.isConnected) {
        submit.disabled = false;
        hint.textContent = tr('在输入框中粘贴剪贴板图片');
        renderImages();
      }
    }
  });
  form.addEventListener('submit', async event => {
    event.preventDefault();
    event.stopPropagation();
    if (saving || pasting) return;
    if (!input.value.trim() && !images.length) { showError(tr('请输入待办内容或粘贴图片')); return; }
    error.hidden = true;
    setSaving(true);
    let saved: Todo;
    try {
      saved = await invoke<Todo>('save_todo_with_images', { id: todo.id, text: input.value, images: todoImagePayload(images) });
    } catch (failure) {
      setSaving(false);
      showError(tr(failure instanceof Error ? failure.message : String(failure)));
      return;
    }
    close();
    onSaved(saved);
    restoreFocus();
  });
  app.append(dialog);
  dialog.showModal();
  renderImages();
}
