import { markdownSummary } from './markdown';
import { svgIcon } from '../../shared/icons';
import { h, getLocale, escapeHtml as esc } from '../../shared/i18n';
import './notes.css';

export type NoteItem = { id: number; content: string; createdAt: number; updatedAt: number };
export function noteTime(timestamp: number, full = false) {
  return new Date(timestamp).toLocaleString(getLocale(), {
    year: full ? 'numeric' : undefined, month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit',
  });
}

export function notesPage(notes: readonly NoteItem[], noteActions: (note: NoteItem) => string) {
  return `<section class="page-body notes-page">
    <div class="notes-toolbar">
      <span>${notes.length} ${h('条笔记')}</span>
      <button type="button" class="primary small" data-action="new-note" aria-haspopup="dialog">${svgIcon('add')}${h('新增笔记')}</button>
    </div>
    <div class="list scroll-area note-list">${notes.length ? notes.map(note => `<article class="note-card">
      <header class="note-card-header">
        <time>${noteTime(note.updatedAt)}</time>
        <div class="note-card-actions">
          <button type="button" class="note-details-button" data-action="note-details" data-id="${note.id}" aria-haspopup="dialog">${svgIcon('expand')}${h('详情')}</button>
          <button type="button" data-action="edit-note" data-id="${note.id}" aria-haspopup="dialog" title="${h('编辑')}" aria-label="${h('编辑')}">${svgIcon('edit')}</button>
          <button type="button" data-action="delete-note" data-id="${note.id}" title="${h('删除')}" aria-label="${h('删除')}">${svgIcon('trash')}</button>
        </div>
      </header>
      <div class="note-content">${esc(markdownSummary(note.content))}</div>
      ${noteActions(note)}
    </article>`).join('') : `<div class="empty"><div class="empty-icon">${svgIcon('edit')}</div><strong>${h('还没有笔记')}</strong></div>`}</div>
  </section>`;
}
