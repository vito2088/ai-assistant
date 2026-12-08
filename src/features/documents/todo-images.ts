import { invoke } from '@tauri-apps/api/core';
import { escapeHtml as esc, h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';

export type TodoImageDraft = { kind: 'existing'; id: number }
  | { kind: 'pasted'; dataUrl: string; previewUrl: string; bytes: number };

const maxImages = 4;
const maxImageBytes = 8 * 1024 * 1024;
const pngPrefix = 'data:image/png;base64,';

export function pastedImages(event: ClipboardEvent) {
  const data = event.clipboardData;
  if (!data) return [];
  const items = Array.from(data.items, item => item.kind === 'file' ? item.getAsFile() : null)
    .filter((file): file is File => file?.type.startsWith('image/') === true);
  return items.length ? items : Array.from(data.files).filter(file => file.type.startsWith('image/'));
}

async function makePng(file: File): Promise<Blob> {
  if (!/^image\/(png|jpeg|webp|gif|bmp|x-ms-bmp|avif)$/.test(file.type)) {
    throw new Error(t('请粘贴 PNG、JPEG、WebP、GIF、BMP 或 AVIF 图片'));
  }
  if (file.size > 32 * 1024 * 1024) throw new Error(t('剪贴板图片太大，请缩小后再粘贴'));
  const bitmap = await createImageBitmap(file).catch(() => { throw new Error(t('无法读取剪贴板图片')); });
  const canvas = document.createElement('canvas');
  try {
    const scale = Math.min(1, 4096 / Math.max(bitmap.width, bitmap.height), Math.sqrt(12_000_000 / (bitmap.width * bitmap.height)));
    canvas.width = Math.max(1, Math.floor(bitmap.width * scale));
    canvas.height = Math.max(1, Math.floor(bitmap.height * scale));
    const context = canvas.getContext('2d');
    if (!context) throw new Error(t('无法读取剪贴板图片'));
    for (;;) {
      context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
      const blob = await new Promise<Blob>((resolve, reject) => {
        canvas.toBlob(value => value ? resolve(value) : reject(new Error(t('无法读取剪贴板图片'))), 'image/png');
      });
      if (blob.size <= maxImageBytes) return blob;
      canvas.width = Math.max(1, Math.floor(canvas.width * 0.8));
      canvas.height = Math.max(1, Math.floor(canvas.height * 0.8));
    }
  } finally {
    bitmap.close();
    canvas.width = canvas.height = 0;
  }
}

function pngDataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const value = reader.result;
      if (typeof value === 'string' && value.startsWith(pngPrefix)) resolve(value);
      else reject(new Error(t('无法读取剪贴板图片')));
    };
    reader.onerror = reader.onabort = () => reject(new Error(t('无法读取剪贴板图片')));
    reader.readAsDataURL(blob);
  });
}

export async function prepareTodoImages(files: readonly File[], current: readonly TodoImageDraft[]) {
  if (files.length + current.length > maxImages) throw new Error(t('每条待办最多保存 4 张图片'));
  let total = current.reduce((bytes, image) => bytes + (image.kind === 'pasted' ? image.bytes : 0), 0);
  const pasted: TodoImageDraft[] = [];
  try {
    for (const file of files) {
      const blob = await makePng(file);
      total += blob.size;
      if (total > 20 * 1024 * 1024) throw new Error(t('每条待办的图片总大小不能超过 20 MB'));
      pasted.push({ kind: 'pasted', dataUrl: await pngDataUrl(blob), previewUrl: URL.createObjectURL(blob), bytes: blob.size });
    }
  } catch (error) {
    releaseTodoImages(pasted);
    throw error;
  }
  return pasted;
}

export function todoImagePayload(images: readonly TodoImageDraft[]) {
  return images.map(image => image.kind === 'existing' ? image : { kind: image.kind, dataUrl: image.dataUrl });
}

export function releaseTodoImages(images: readonly TodoImageDraft[]) {
  for (const image of images) if (image.kind === 'pasted') URL.revokeObjectURL(image.previewUrl);
}

export function todoImageStrip(images: readonly TodoImageDraft[], disabled: boolean) {
  if (!images.length) return '';
  return `<ul class="todo-image-strip" aria-label="${h('待办图片')}">${images.map((image, index) => {
    const label = h('第 {0} 张图片', [index + 1]);
    const preview = image.kind === 'pasted'
      ? `<img src="${esc(image.previewUrl)}" alt="${label}" />`
      : `<img data-todo-image-id="${image.id}" alt="${label}" hidden /><span class="todo-image-placeholder" aria-label="${label}">${svgIcon('image')}</span>`;
    return `<li class="todo-image-tile">${preview}<button type="button" data-remove-todo-image="${index}" ${disabled ? 'disabled' : ''} title="${h('移除图片')}" aria-label="${h('移除第 {0} 张图片', [index + 1])}">${svgIcon('close')}</button></li>`;
  }).join('')}</ul>`;
}

function readTodoImage(todoId: number, imageId: number) {
  return invoke<string>('read_todo_image', { todoId, imageId });
}

export function loadTodoThumbnails(container: HTMLElement, todoId: number) {
  container.querySelectorAll<HTMLImageElement>('[data-todo-image-id]').forEach(image => {
    void readTodoImage(todoId, Number(image.dataset.todoImageId)).then(url => {
      if (!image.isConnected) return;
      image.src = url;
      image.hidden = false;
      image.nextElementSibling?.remove();
    }).catch(() => image.nextElementSibling?.setAttribute('title', t('这张待办图片已不存在')));
  });
}

export function openTodoImages(app: HTMLElement, todoId: number, imageIds: readonly number[]) {
  if (!imageIds.length || app.querySelector('.todo-images-dialog')) return;
  const dialog = document.createElement('dialog');
  dialog.className = 'todo-images-dialog';
  dialog.setAttribute('aria-labelledby', 'todo-images-title');
  dialog.innerHTML = `<div class="compact-dialog-heading"><strong id="todo-images-title">${h('待办图片')}</strong><button type="button" class="icon-button" data-close-images autofocus aria-label="${h('关闭')}">${svgIcon('close')}</button></div>
    <div class="todo-image-view"><img hidden /><p role="status"></p></div>
    ${imageIds.length > 1 ? `<div class="todo-image-navigation"><button type="button" class="open-button" data-previous-image>${h('上一张')}</button><span aria-live="polite"></span><button type="button" class="open-button" data-next-image>${h('下一张')}</button></div>` : ''}`;
  const image = dialog.querySelector<HTMLImageElement>('img')!;
  const status = dialog.querySelector<HTMLElement>('[role=status]')!;
  const previous = dialog.querySelector<HTMLButtonElement>('[data-previous-image]');
  const next = dialog.querySelector<HTMLButtonElement>('[data-next-image]');
  const count = dialog.querySelector<HTMLElement>('.todo-image-navigation span');
  let position = 0;
  let loadRevision = 0;

  const show = async (index: number) => {
    position = index;
    const revision = ++loadRevision;
    image.hidden = true;
    status.hidden = false;
    status.textContent = t('正在加载图片…');
    if (previous) previous.disabled = index === 0;
    if (next) next.disabled = index === imageIds.length - 1;
    if (count) count.textContent = `${index + 1} / ${imageIds.length}`;
    try {
      const url = await readTodoImage(todoId, imageIds[index]);
      if (!dialog.isConnected || loadRevision !== revision) return;
      image.alt = t('第 {0} 张图片', [index + 1]);
      image.src = url;
      image.hidden = false;
      status.hidden = true;
    } catch (error) {
      if (dialog.isConnected && loadRevision === revision) status.textContent = t(String(error));
    }
  };
  previous?.addEventListener('click', () => { if (position > 0) void show(position - 1); });
  next?.addEventListener('click', () => { if (position + 1 < imageIds.length) void show(position + 1); });
  dialog.querySelector('[data-close-images]')?.addEventListener('click', () => dialog.close());
  dialog.addEventListener('close', () => {
    dialog.remove();
    app.querySelector<HTMLElement>(`[data-action="view-todo-images"][data-id="${todoId}"]`)?.focus({ preventScroll: true });
  });
  app.append(dialog);
  dialog.showModal();
  void show(0);
}
