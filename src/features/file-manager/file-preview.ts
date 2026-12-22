import { escapeHtml as esc, h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import { openPath, readDocumentPreview, readPreviewData, readWorkbookPreview, type FileEntry } from './file-api';
import { previewFormat } from './preview-formats';
import { delimitedRows, showTable } from './preview-table';
import './file-preview.css';

const TEXT_LIMIT = 2 * 1024 * 1024;

export function decodePreview(data: Uint8Array) {
  const truncated = data.byteLength > TEXT_LIMIT;
  const bytes = data.subarray(0, TEXT_LIMIT);
  const bom = (bytes[0] === 0xff && bytes[1] === 0xfe) ? 'utf-16le'
    : (bytes[0] === 0xfe && bytes[1] === 0xff) ? 'utf-16be' : null;
  for (const encoding of bom ? [bom] : ['utf-8', 'gb18030', 'windows-1252']) {
    try {
      const text = new TextDecoder(encoding, { fatal: true }).decode(bytes, { stream: truncated });
      if (!/[\u0000-\u0008\u000b\u000c\u000e-\u001a]/.test(text)) return { text, truncated };
    } catch { /* Try the next common local text encoding. */ }
  }
  throw new Error(t('无法将此文件读取为文本'));
}

function showText(host: HTMLElement, text: string) {
  const content = document.createElement('pre');
  content.className = 'file-preview-text';
  content.textContent = text || t('此文件没有可显示的内容');
  host.replaceChildren(content);
}

export function showFilePreview(entry: FileEntry) {
  const format = previewFormat(entry.name);
  if (entry.directory || !format || document.querySelector('.file-preview[open]')) return;
  const dialog = document.createElement('dialog');
  dialog.className = 'file-preview';
  dialog.setAttribute('aria-labelledby', 'files-preview-title');
  dialog.innerHTML = `<header>
    <h2 id="files-preview-title" title="${esc(entry.name)}">${esc(entry.name)}</h2>
    <button type="button" data-preview-system>${svgIcon('expand')}${h('用系统打开')}</button>
    <button type="button" data-preview-close aria-label="${h('关闭')}" autofocus>${svgIcon('close')}</button>
  </header><p class="file-preview-message loading-state" role="status">${h('正在读取预览…')}</p><div class="file-preview-content"></div>`;
  const status = dialog.querySelector<HTMLElement>('[role="status"]')!;
  const body = dialog.querySelector<HTMLElement>('.file-preview-content')!;
  const origin = document.activeElement;
  const controller = new AbortController();
  const { signal } = controller;
  const message = (text: string) => {
    if (signal.aborted) return;
    status.classList.toggle('loading-state', text === t('正在读取预览…'));
    status.textContent = text;
    status.hidden = !text;
  };
  const report = (error: unknown) => {
    const detail = error instanceof Error ? error.message : t(String(error));
    message(t('无法预览文件：{0}', [detail]));
  };
  const note = (truncated: boolean) => message(truncated ? t('当前仅显示文件的部分内容') : '');
  const close = () => {
    dialog.close();
    controller.abort();
    dialog.remove();
    if (origin instanceof HTMLElement && origin.isConnected) origin.focus({ preventScroll: true });
  };
  const system = dialog.querySelector<HTMLButtonElement>('[data-preview-system]')!;
  system.addEventListener('click', async () => {
    system.disabled = true;
    try { await openPath(entry.path); }
    catch (error) { message(t('文件操作失败：{0}', [t(String(error))])); }
    finally { system.disabled = false; }
  });
  dialog.querySelector('[data-preview-close]')!.addEventListener('click', close);
  dialog.addEventListener('cancel', event => { event.preventDefault(); close(); });
  document.body.append(dialog);
  dialog.showModal();

  async function showWorkbook() {
    const initial = await readWorkbookPreview(entry.path, 0);
    if (signal.aborted) return;
    body.innerHTML = `<div class="file-preview-tools"><label>${h('工作表')} <select></select></label></div><div class="file-preview-table"></div>`;
    const sheet = body.querySelector('select')!;
    const table = body.querySelector<HTMLElement>('.file-preview-table')!;
    sheet.replaceChildren(...initial.sheets.map((name, index) => new Option(name, String(index))));
    const display = (book: typeof initial) => {
      showTable(table, book.rows, book.firstRow, book.firstColumn);
      note(book.truncated);
    };
    display(initial);
    let shown = sheet.value;
    sheet.addEventListener('change', async () => {
      sheet.disabled = true;
      message(t('正在读取预览…'));
      try {
        const book = await readWorkbookPreview(entry.path, Number(sheet.value));
        if (!signal.aborted) { display(book); shown = sheet.value; }
      } catch (error) {
        sheet.value = shown;
        report(error);
      } finally {
        sheet.disabled = false;
      }
    });
  }

  async function load() {
    if (!format) return;
    if (format.kind === 'workbook') return showWorkbook();
    if (format.kind === 'document') {
      const document = await readDocumentPreview(entry.path);
      if (!signal.aborted) { showText(body, document.text); note(document.truncated); }
      return;
    }
    const isText = format.kind === 'text' || format.kind === 'delimited';
    const buffer = await readPreviewData(entry.path, isText);
    const data = new Uint8Array(buffer);
    if (signal.aborted) return;
    if (format.kind === 'text' || format.kind === 'delimited') {
      const { text, truncated } = decodePreview(data);
      if (format.kind === 'text') {
        showText(body, text);
        note(truncated);
      } else if (format.kind === 'delimited') {
        body.classList.add('file-preview-table');
        const result = delimitedRows(text, format.delimiter);
        showTable(body, result.rows);
        note(truncated || result.truncated);
      }
    } else if (format.kind === 'pdf') {
      const { showPdf } = await import('./preview-pdf');
      message('');
      await showPdf(body, data, signal, report);
    } else if ('mime' in format) {
      const url = URL.createObjectURL(new Blob([data], { type: format.mime }));
      const media = document.createElement(format.kind === 'image' ? 'img' : format.kind);
      if (media instanceof HTMLImageElement) media.alt = entry.name;
      else { media.controls = true; media.preload = 'metadata'; }
      media.addEventListener('error', () => report(new Error(t('当前系统无法播放或显示此文件'))), { once: true });
      signal.addEventListener('abort', () => {
        media.removeAttribute('src');
        if (media instanceof HTMLMediaElement) media.load();
        URL.revokeObjectURL(url);
      }, { once: true });
      media.src = url;
      body.classList.add('file-preview-media');
      body.replaceChildren(media);
      message('');
    }
  }
  void load().catch(report);
}
