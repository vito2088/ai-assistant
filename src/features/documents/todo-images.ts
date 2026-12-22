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
  if (files.length + current.length > maxImages) throw new Error(t('每个事项最多保存 4 张图片'));
  let total = current.reduce((bytes, image) => bytes + (image.kind === 'pasted' ? image.bytes : 0), 0);
  const pasted: TodoImageDraft[] = [];
  try {
    for (const file of files) {
      const blob = await makePng(file);
      total += blob.size;
      if (total > 20 * 1024 * 1024) throw new Error(t('每个事项的图片总大小不能超过 20 MB'));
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

export function todoImageStrip(images: readonly TodoImageDraft[], disabled: boolean, removable = true) {
  if (!images.length) return '';
  return `<ul class="todo-image-strip" aria-label="${h('事项图片')}">${images.map((image, index) => {
    const label = h('第 {0} 张图片', [index + 1]);
    const preview = image.kind === 'pasted'
      ? `<img src="${esc(image.previewUrl)}" alt="${label}" />`
      : `<img data-todo-image-id="${image.id}" alt="${label}" hidden /><span class="todo-image-placeholder" aria-label="${label}">${svgIcon('image')}</span>`;
    return `<li class="todo-image-tile"><button type="button" data-preview-image="${index}" title="${h('查看图片')}" aria-label="${label}" ${disabled ? 'disabled' : ''}>${preview}</button>${removable ? `<button type="button" data-remove-todo-image="${index}" ${disabled ? 'disabled' : ''} title="${h('移除图片')}" aria-label="${h('移除第 {0} 张图片', [index + 1])}">${svgIcon('close')}</button>` : ''}</li>`;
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
    }).catch(() => image.nextElementSibling?.setAttribute('title', t('这张事项图片已不存在')));
  });
}

export function openTodoImages(app: HTMLElement, todoId: number, images: readonly (number | TodoImageDraft)[], start = 0) {
  if (!images[start] || app.querySelector('.todo-images-dialog')) return;
  const dialog = document.createElement('dialog');
  dialog.className = 'todo-images-dialog';
  dialog.setAttribute('aria-labelledby', 'todo-images-title');
  dialog.innerHTML = `<div class="compact-dialog-heading"><strong id="todo-images-title">${h('事项图片')}</strong><button type="button" class="icon-button" data-close-images autofocus aria-label="${h('关闭')}">${svgIcon('close')}</button></div>
    <div class="todo-image-view"><img hidden /><p role="status"></p></div>
    <div class="todo-image-navigation">
      ${images.length > 1 ? `<button class="icon-button" data-previous aria-label="${h('上一张')}">${svgIcon('arrow-left')}</button><span data-count aria-live="polite"></span><button class="icon-button" data-next aria-label="${h('下一张')}">${svgIcon('arrow-right')}</button>` : ''}
      <button class="icon-button" data-minus aria-label="${h('缩小')}">−</button>
      <button class="text-button" data-fit title="${h('适应窗口')}"></button>
      <button class="icon-button" data-plus aria-label="${h('放大')}">+</button>
      <button class="open-button" data-copy>${svgIcon('copy')} ${h('复制图片')}</button>
    </div><div class="todo-copy-result" aria-live="polite"></div>`;
  const image = dialog.querySelector('img')!;
  const view = dialog.querySelector<HTMLElement>('.todo-image-view')!;
  const status = dialog.querySelector<HTMLElement>('[role=status]')!;
  const feedback = dialog.querySelector<HTMLElement>('.todo-copy-result')!;
  const button = (name: string) => dialog.querySelector<HTMLButtonElement>(`[data-${name}]`)!;
  const previous = button('previous'), next = button('next'), copy = button('copy');
  const minus = button('minus'), plus = button('plus'), fit = button('fit');
  let position = start;
  let revision = 0;
  let scale = 1;
  const zoom = (level: number) => {
    if (image.hidden) return;
    const old = scale;
    scale = Math.min(8, Math.max(0.1, level));
    const centerX = (view.scrollLeft + view.clientWidth / 2) / Math.max(view.clientWidth, image.naturalWidth * old);
    const centerY = (view.scrollTop + view.clientHeight / 2) / Math.max(view.clientHeight, image.naturalHeight * old);
    image.style.width = `${image.naturalWidth * scale}px`;
    view.scrollLeft = centerX * view.scrollWidth - view.clientWidth / 2;
    view.scrollTop = centerY * view.scrollHeight - view.clientHeight / 2;
    fit.textContent = `${Math.round(scale * 100)}%`;
    minus.disabled = scale <= .1;
    plus.disabled = scale >= 8;
  };
  const fitImage = () => zoom(Math.min(1, view.clientWidth / image.naturalWidth, view.clientHeight / image.naturalHeight));
  const show = async (index: number) => {
    if (!images[index]) return;
    position = index;
    const current = ++revision;
    image.hidden = true;
    status.hidden = false;
    status.classList.add('loading-state');
    status.textContent = t('正在加载图片…');
    feedback.textContent = '';
    copy.disabled = plus.disabled = minus.disabled = fit.disabled = true;
    fit.textContent = '—';
    if (previous) previous.disabled = index === 0;
    if (next) next.disabled = index === images.length - 1;
    const count = dialog.querySelector('[data-count]');
    if (count) count.textContent = `${index + 1} / ${images.length}`;
    try {
      const item = images[index];
      const url = typeof item === 'number' ? await readTodoImage(todoId, item)
        : item.kind === 'existing' ? await readTodoImage(todoId, item.id) : item.dataUrl;
      if (!dialog.isConnected || revision !== current) return;
      image.src = url;
      image.alt = t('第 {0} 张图片', [index + 1]);
      await image.decode();
      if (!dialog.isConnected || revision !== current) return;
      image.hidden = false;
      status.hidden = true;
      copy.disabled = fit.disabled = false;
      fitImage();
    } catch (error) {
      if (revision === current) {
        status.classList.remove('loading-state');
        status.textContent = t(String(error));
      }
    }
  };
  copy.onclick = async () => {
    const current = revision;
    copy.disabled = true;
    try {
      const binary = atob(image.src.slice(pngPrefix.length));
      const png = new Blob([Uint8Array.from(binary, c => c.charCodeAt(0))], { type: 'image/png' });
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': png })]);
      if (revision === current) feedback.textContent = t('图片已复制');
    } catch (error) {
      if (revision === current) feedback.textContent = t('复制失败：{0}', [String(error)]);
    } finally {
      if (revision === current) copy.disabled = false;
    }
  };
  if (previous) previous.onclick = () => void show(position - 1);
  if (next) next.onclick = () => void show(position + 1);
  minus.onclick = () => zoom(scale / 1.4);
  plus.onclick = () => zoom(scale * 1.4);
  fit.onclick = fitImage;
  image.onclick = () => scale < 1 ? zoom(1) : scale === 1 ? zoom(2) : fitImage();
  view.addEventListener('wheel', event => {
    if (!event.ctrlKey) return;
    event.preventDefault();
    zoom(scale * (event.deltaY > 0 ? .85 : 1.18));
  }, { passive: false });
  dialog.addEventListener('keydown', event => {
    if (event.key === 'ArrowLeft') previous?.click();
    else if (event.key === 'ArrowRight') next?.click();
    else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'c') copy.click();
    else return;
    event.preventDefault();
  });
  button('close-images').onclick = () => dialog.close();
  dialog.addEventListener('close', () => { revision++; dialog.remove(); });
  app.append(dialog);
  dialog.showModal();
  void show(start);
}
