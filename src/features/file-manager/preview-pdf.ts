import { getDocument, GlobalWorkerOptions, type RenderTask } from 'pdfjs-dist/legacy/build/pdf.mjs';
import worker from 'pdfjs-dist/legacy/build/pdf.worker.min.mjs?url';
import { h, t } from '../../shared/i18n';

GlobalWorkerOptions.workerSrc = worker;

export async function showPdf(root: HTMLElement, data: Uint8Array<ArrayBuffer>, signal: AbortSignal, report: (error: unknown) => void) {
  if (signal.aborted) return;
  const assets = new URL(import.meta.env.DEV ? '/node_modules/pdfjs-dist/' : './pdf-assets/', document.baseURI);
  const task = getDocument({
    data, cMapUrl: new URL('cmaps/', assets).href, cMapPacked: true,
    standardFontDataUrl: new URL('standard_fonts/', assets).href, isEvalSupported: false,
    maxImageSize: 16_000_000, canvasMaxAreaInBytes: 64_000_000,
  });
  let render: RenderTask | undefined;
  signal.addEventListener('abort', () => {
    render?.cancel();
    void task.destroy().catch(() => {});
  }, { once: true });
  const pdf = await task.promise;
  if (signal.aborted) return;

  root.innerHTML = `<div class="file-preview-tools">
    <button type="button" data-pdf-page="-1" aria-label="${h('上一页')}">${h('上一页')}</button>
    <output aria-live="polite"></output>
    <button type="button" data-pdf-page="1" aria-label="${h('下一页')}">${h('下一页')}</button>
    <button type="button" data-pdf-zoom="-1" aria-label="${h('缩小')}">−</button>
    <span data-pdf-scale></span>
    <button type="button" data-pdf-zoom="1" aria-label="${h('放大')}">+</button>
  </div><div class="file-preview-pdf-stage"></div>`;
  const stage = root.querySelector<HTMLElement>('.file-preview-pdf-stage')!;
  const progress = root.querySelector('output')!;
  const scaleLabel = root.querySelector<HTMLElement>('[data-pdf-scale]')!;
  const previous = root.querySelector<HTMLButtonElement>('[data-pdf-page="-1"]')!;
  const next = root.querySelector<HTMLButtonElement>('[data-pdf-page="1"]')!;
  let page = 1;
  let zoom = 1;
  let revision = 0;

  async function draw() {
    const request = ++revision;
    const number = page;
    const ratio = zoom;
    previous.disabled = number <= 1;
    next.disabled = number >= pdf.numPages;
    progress.value = t('第 {0} / {1} 页', [number, pdf.numPages]);
    scaleLabel.textContent = `${Math.round(zoom * 100)}%`;
    render?.cancel();
    try {
      const sheet = await pdf.getPage(number);
      if (signal.aborted || request !== revision) return;
      const base = sheet.getViewport({ scale: 1 });
      if (base.width <= 0 || base.height <= 0) throw new Error(t('无法显示此 PDF 页面'));
      const width = Math.min(900, Math.max(120, stage.clientWidth - 24));
      const scale = Math.min(ratio * width / base.width, 8192 / Math.max(base.width, base.height));
      const viewport = sheet.getViewport({ scale });
      const dpr = Math.min(devicePixelRatio || 1, 2, Math.sqrt(16_000_000 / (viewport.width * viewport.height)));
      const canvas = document.createElement('canvas');
      canvas.setAttribute('aria-label', progress.value);
      canvas.width = Math.max(1, Math.floor(viewport.width * dpr));
      canvas.height = Math.max(1, Math.floor(viewport.height * dpr));
      canvas.style.width = `${viewport.width}px`;
      canvas.style.height = `${viewport.height}px`;
      const context = canvas.getContext('2d');
      if (!context) throw new Error(t('无法显示此 PDF 页面'));
      render = sheet.render({ canvasContext: context, viewport, transform: [dpr, 0, 0, dpr, 0, 0] });
      await render.promise;
      if (signal.aborted || request !== revision) return;
      stage.replaceChildren(canvas);
      stage.scrollTo(0, 0);
    } catch (error) {
      if (!signal.aborted && request === revision) report(error);
    }
  }

  root.querySelector('.file-preview-tools')!.addEventListener('click', event => {
    const button = (event.target as Element).closest('button');
    if (!button) return;
    if (button.dataset.pdfPage) page = Math.max(1, Math.min(pdf.numPages, page + Number(button.dataset.pdfPage)));
    if (button.dataset.pdfZoom) zoom = Math.max(0.5, Math.min(3, zoom + Number(button.dataset.pdfZoom) * 0.25));
    void draw();
  });
  await draw();
}
