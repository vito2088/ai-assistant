import { attachMarkdown, markdown } from './markdown';
import { confirm } from '../../shared/app-dialog';
import { h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import { noteTime, type NoteItem } from './notes-view';

function noteDialog(title: string, restoreFocus: () => void) {
  if (document.querySelector('.note-dialog')) return null;
  const dialog = document.createElement('dialog');
  dialog.className = 'note-dialog';
  dialog.setAttribute('aria-labelledby', 'note-dialog-title');
  dialog.innerHTML = `<header class="note-dialog-heading">
    <h2 id="note-dialog-title"></h2>
    <button type="button" data-note-close class="icon-button" aria-label="${h('关闭')}">${svgIcon('close')}</button>
  </header>`;
  dialog.querySelector('#note-dialog-title')!.textContent = title;
  dialog.addEventListener('close', () => {
    dialog.remove();
    restoreFocus();
  }, { once: true });
  document.body.append(dialog);
  return dialog;
}

export function openNoteDetails(note: NoteItem, restoreFocus: () => void) {
  const dialog = noteDialog(t('笔记详情'), restoreFocus);
  if (!dialog) return;
  const time = document.createElement('time');
  time.className = 'note-dialog-time';
  time.textContent = noteTime(note.updatedAt, true);
  const content = document.createElement('div');
  content.className = 'note-details-content md-body';
  content.tabIndex = 0;
  content.setAttribute('aria-label', t('笔记内容'));
  content.innerHTML = markdown(note.content);
  dialog.append(time, content);
  dialog.querySelector('[data-note-close]')!.addEventListener('click', () => dialog.close());
  dialog.showModal();
  content.focus({ preventScroll: true });
}

export function openNoteEditor(note: NoteItem | null, save: (id: number | null, content: string) => Promise<void>, restoreFocus: () => void) {
  const dialog = noteDialog(note ? t('编辑笔记') : t('新增笔记'), restoreFocus);
  if (!dialog) return;
  dialog.insertAdjacentHTML('beforeend', `<form id="note-form" class="note-editor-form">
    <label for="note-edit-content">${h('笔记内容')}</label>
    <textarea id="note-edit-content" name="content" rows="8" maxlength="2000" placeholder="${h('随手记下想法、线索或临时信息…')}" aria-describedby="note-editor-error"></textarea>
    <p class="form-error" id="note-editor-error" role="alert" hidden></p>
    <footer class="note-editor-actions">
      <button type="button" class="text-button" data-note-close>${h('取消')}</button>
      <button type="submit" class="primary small">${note ? h('保存修改') : h('保存笔记')}</button>
    </footer>
  </form>`);
  const form = dialog.querySelector('form')!;
  const input = form.querySelector('textarea')!;
  const submit = form.querySelector<HTMLButtonElement>('button[type="submit"]')!;
  const closeButtons = dialog.querySelectorAll<HTMLButtonElement>('[data-note-close]');
  const error = form.querySelector<HTMLElement>('#note-editor-error')!;
  input.value = note?.content ?? '';
  const initial = input.value;
  const edit = attachMarkdown(input);
  const submitLabel = submit.textContent;
  let saving = false;
  let confirming = false;

  function showError(message: string) {
    error.textContent = message;
    error.hidden = !message;
  }
  const cancel = async () => {
    if (saving || confirming) return;
    if (input.value !== initial) {
      confirming = true;
      const discard = await confirm(t('丢弃尚未保存的笔记修改？'), {
        title: t('未保存的修改'), okLabel: t('丢弃修改'), destructive: true,
      });
      confirming = false;
      if (!discard) return;
    }
    dialog.close();
  };
  closeButtons.forEach(button => button.addEventListener('click', () => void cancel()));
  dialog.addEventListener('cancel', event => {
    event.preventDefault();
    void cancel();
  });
  input.addEventListener('input', () => showError(''));
  form.addEventListener('submit', async event => {
    event.preventDefault();
    if (saving || confirming) return;
    if (!input.value.trim()) {
      showError(t('请输入笔记内容'));
      edit();
      input.focus();
      return;
    }
    saving = true;
    showError('');
    input.readOnly = true;
    submit.disabled = true;
    closeButtons.forEach(button => { button.disabled = true; });
    submit.textContent = t('保存中…');
    try {
      await save(note?.id ?? null, input.value);
      dialog.close();
    } catch (reason) {
      showError(t(reason instanceof Error ? reason.message : String(reason)));
      edit();
      input.focus();
    } finally {
      saving = false;
      input.readOnly = false;
      submit.disabled = false;
      closeButtons.forEach(button => { button.disabled = false; });
      submit.textContent = submitLabel;
    }
  });
  dialog.showModal();
  input.focus({ preventScroll: true });
}
