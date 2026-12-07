import { t as tr, h, getLocale, escapeHtml as esc } from '../../shared/i18n';

export type NoteItem = { id: number; content: string; createdAt: number; updatedAt: number };
type NoteComposer = { noteDraft: string; noteError: string; editingNoteId: number | null; savingNote: boolean };

export function notesPage(notes: readonly NoteItem[], { noteDraft, noteError, editingNoteId, savingNote }: NoteComposer, noteActions: (note: NoteItem) => string) {
  const noteTime = (timestamp: number) => new Date(timestamp).toLocaleString(getLocale(), { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' });
  return `<section class="page-body">
    <form id="note-form" class="note-composer">
      <textarea name="content" maxlength="2000" placeholder="${h("随手记下想法、线索或临时信息…")}" aria-label="${h("速记内容")}">${esc(noteDraft)}</textarea>
      <div class="note-composer-actions">${editingNoteId !== null ? `<button type="button" class="text-button" data-action="cancel-note-edit">${h("取消编辑")}</button>` : '<span></span>'}<button type="submit" class="primary small" ${savingNote ? 'disabled' : ''}>${savingNote ? tr("保存中…") : editingNoteId !== null ? tr("保存修改") : tr("保存速记")}</button></div>
    </form>
    ${noteError ? `<p class="form-error" role="alert">${esc(noteError)}</p>` : ''}
    <div class="summary"><span>${notes.length} ${h("条速记")}</span></div>
    <div class="list scroll-area note-list ${notes.length ? '' : 'is-empty'}">${notes.length ? notes.map(note => `<article class="note-row">
      <div class="note-content">${esc(note.content)}</div>
      <div class="note-meta"><time>${noteTime(note.updatedAt)}</time><div><button data-action="edit-note" data-id="${note.id}">${h("编辑")}</button><button data-action="delete-note" data-id="${note.id}">${h("删除")}</button></div></div>
      ${noteActions(note)}
    </article>`).join('') : `<div class="empty"><div class="empty-icon">✎</div><strong>${h("还没有速记")}</strong><span>${h("在上方输入，随时保存一条")}</span></div>`}</div>
  </section>`;
}
