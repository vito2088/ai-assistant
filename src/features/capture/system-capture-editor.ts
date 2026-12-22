import { t, h, setLocale } from '../../shared/i18n';
import { invoke } from '@tauri-apps/api/core';
import { emit } from '@tauri-apps/api/event';
import { join } from '@tauri-apps/api/path';
import { pickSave } from '../file-manager/file-picker';
import './system-capture-editor.css';
import '../../shared/loading.css';
import '../../shared/context-menu';
import { captureIcon } from './capture-icons';
import { translateCaptureText } from './capture-translation';
import { captureTextPreferences } from './capture-preferences';

type Point = { x: number; y: number };
type Rect = Point & { width: number; height: number };
type Kind = 'select' | 'pen' | 'arrow' | 'rectangle' | 'ellipse' | 'text' | 'mosaic' | 'step';
type Mark = { kind: Kind; points: Point[]; color: string; width: number; text?: string };
type CaptureSession = { id: string; path: string };
const recording = false;
let sessionId: string | null = null;
const root = document.querySelector<HTMLDivElement>('#capture-root')!;
let region: Rect | null = null;
let tool: Kind = 'select';
let marks: Mark[] = [], redo: Mark[] = [];
let draft: Mark | null = null;
let color = '#ff4d5a', thickness = 4;
let drag: { start: Point; original: Rect | null; operation: string } | null = null;
let activePointerId: number | null = null;
let completing = false; const counting = false, toolbar = false;
let image: ImageBitmap | undefined;
const canvas = document.createElement('canvas');
const ctx = canvas.getContext('2d')!;
const border = document.createElement('div'); border.className = 'selection';
const bar = document.createElement('div'); bar.className = 'capture-actions';
const dock = document.createElement('div'); dock.className = 'capture-dock';
const ocrPanel = document.createElement('section'); ocrPanel.className = 'capture-ocr'; ocrPanel.hidden = true;
let ocrText = '', ocrError = '', ocrLoading = false, ocrRunning = false, ocrQueued = false, ocrRevision = 0;
let autoOcr = false, ocrOpen = false, ocrDismissed = false, sourceVisible = false;
let aiEnabled = true, autoTranslate = false, translateRequested = false;
let translatedText = '', translationError = '', translating = false;
let translationController: AbortController | undefined;
ocrPanel.id = 'capture-ocr-result';
let ocrTimer: number | undefined;
let ocrModule: typeof import('./capture-ocr') | undefined;
const hint = document.createElement('div'); hint.className = 'capture-hint';
const textInput = document.createElement('textarea'); textInput.className = 'annotation-text'; textInput.placeholder = t("输入文字，Ctrl+Enter 确认"); textInput.hidden = true;
let textPoint: Point | null = null;
const names: [Kind, string, string][] = [
  ['rectangle', '矩形 (R)', '□'], ['ellipse', '椭圆 (O)', '○'], ['arrow', '箭头 (A)', '↗'],
  ['pen', '画笔 (P)', '✎'], ['mosaic', '马赛克 (M)', '▦'], ['text', '文字 (T)', 'T'],
  ['step', '序号 (N)', '①'], ['select', '选区 (V)', '⌖'],
];
function button(action: string, label: string, text = label, extra = '') {
  const attrs = extra.includes('class="') ? extra.replace('class="', 'class="capture-icon-button ') : `class="capture-icon-button" ${extra}`;
  const icon = action === 'done' && recording ? 'play' : action === 'pause' && text === t("继续") ? 'play' : action;
  return `<button type="button" data-do="${action}" title="${h(label)}" aria-label="${h(label)}" ${names.some(([kind]) => kind === action) ? `aria-pressed="${tool === action}"` : ''} ${attrs}>${captureIcon(icon)}</button>`;
}
function renderBar() {
  if (toolbar) return;
  const regions = button('full', t("全屏")) + button('last', t("上次选区"));
  bar.innerHTML = `${recording ? regions : ''}${recording ? '' : names.map(([kind, label, icon]) => button(kind, label, icon, `class="${tool === kind ? 'active' : ''}"`)).join('')}${recording ? '' : `<span class="separator"></span><input id="color" type="color" aria-label="${h("标注颜色")}" value="` + color + `"><select id="width" aria-label="${h("线条粗细")}"><option value="2">${h("细")}</option><option value="4">${h("中")}</option><option value="8">${h("粗")}</option></select>` + button('undo', t("撤销 Ctrl+Z"), '↶', marks.length ? '' : 'disabled') + button('redo', t("重做 Ctrl+Shift+Z"), '↷', redo.length ? '' : 'disabled') + regions + button('pin', t("固定到桌面"), t("固定"), region ? '' : 'disabled')}${button('cancel', t("取消 Esc"), t("取消"))}${button('done', recording ? t("倒计时后开始录制") : t("复制并完成 Enter"), recording ? t("开始录制") : t("完成"), `class="primary" ${region ? '' : 'disabled'}`)}`;
  if (!recording) bar.querySelector('[data-do="cancel"]')!.insertAdjacentHTML('beforebegin', button('save', t('另存为本地图片 Ctrl+S'), '', region ? '' : 'disabled'));
  if (!recording) bar.querySelector('[data-do="save"]')!.insertAdjacentHTML('beforebegin', button('ocr', t('识别文字'), '', `aria-controls="capture-ocr-result" aria-expanded="${ocrOpen && sourceVisible}" class="${ocrOpen && sourceVisible ? 'active' : ''}" ${region ? '' : 'disabled'}`));
  if (!recording) bar.querySelector('[data-do="save"]')!.insertAdjacentHTML('beforebegin', button('translate', t('翻译文字（AI）'), '', `aria-controls="capture-ocr-result" aria-expanded="${ocrOpen && translateRequested}" class="capture-translate-button ${ocrOpen && translateRequested ? 'active' : ''}" ${region && aiEnabled ? '' : 'disabled'}`));
  bar.querySelector('[data-do="translate"]')?.insertAdjacentHTML('beforeend', '<span class="capture-ai-badge">AI</span>');
  const width = bar.querySelector<HTMLSelectElement>('#width'); if (width) width.value = String(thickness);
  positionBar();
}
function scale() { return { x: canvas.width / innerWidth, y: canvas.height / innerHeight }; }
function point(e: PointerEvent): Point { const s = scale(); return { x: Math.max(0, Math.min(canvas.width, e.clientX * s.x)), y: Math.max(0, Math.min(canvas.height, e.clientY * s.y)) }; }
function rect(a: Point, b: Point): Rect { return { x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), width: Math.abs(a.x - b.x), height: Math.abs(a.y - b.y) }; }
function inside(p: Point, r: Rect) { return p.x >= r.x && p.x <= r.x + r.width && p.y >= r.y && p.y <= r.y + r.height; }
function endpoint(kind: Kind, a: Point, p: Point, r: Rect, shift: boolean): Point {
  if (kind !== 'arrow' && (!shift || !['rectangle','ellipse'].includes(kind))) return { x: Math.max(r.x,Math.min(r.x+r.width,p.x)), y: Math.max(r.y,Math.min(r.y+r.height,p.y)) };
  let dx = p.x - a.x, dy = p.y - a.y;
  if (shift && kind === 'arrow') {
    const angle = Math.round(Math.atan2(dy, dx) / (Math.PI / 4)) * Math.PI / 4, length = Math.hypot(dx, dy);
    dx = length * Math.cos(angle); dy = length * Math.sin(angle);
  } else if (shift && (kind === 'rectangle' || kind === 'ellipse')) {
    const side = Math.max(Math.abs(dx), Math.abs(dy)); dx = dx < 0 ? -side : side; dy = dy < 0 ? -side : side;
  }
  let ratio = 1;
  for (const [delta, origin, low, high] of [[dx, a.x, r.x, r.x + r.width], [dy, a.y, r.y, r.y + r.height]]) {
    if (delta > 0) ratio = Math.min(ratio, (high - origin) / delta);
    else if (delta < 0) ratio = Math.min(ratio, (low - origin) / delta);
  }
  return { x: a.x + dx * Math.max(0, ratio), y: a.y + dy * Math.max(0, ratio) };
}
function positionBar() {
  const container = recording ? bar : dock;
  const s = scale();
  const { offsetWidth: width, offsetHeight: height } = container;
  let left = (innerWidth - width) / 2;
  let top = recording ? 80 : innerHeight - height - 20;
  if (region) {
    left = recording ? region.x / s.x : (region.x + region.width) / s.x - width;
    const bottom = (region.y + region.height) / s.y;
    const above = region.y / s.y - height - 10;
    top = bottom + height + 20 <= innerHeight ? bottom + 10
      : above >= 10 || recording ? above : bottom - height - 10;
  }
  container.style.left = `${Math.max(8, Math.min(innerWidth - width - 8, left))}px`;
  container.style.top = `${Math.max(8, Math.min(innerHeight - height - 8, top))}px`;
}
function renderOcr() {
  ocrPanel.hidden = recording || !ocrOpen;
  const toggle = bar.querySelector('[data-do="ocr"]');
  toggle?.setAttribute('aria-expanded', String(ocrOpen && sourceVisible)); toggle?.classList.toggle('active', ocrOpen && sourceVisible);
  const translateToggle = bar.querySelector('[data-do="translate"]');
  translateToggle?.setAttribute('aria-expanded', String(ocrOpen && translateRequested)); translateToggle?.classList.toggle('active', ocrOpen && translateRequested);
  if (ocrPanel.hidden) { positionBar(); return; }
  const closeButton = `<button type="button" class="ocr-close" data-do="close-ocr" title="${h('关闭结果')}" aria-label="${h('关闭结果')}">${captureIcon('cancel')}</button>`;
  const loading = ocrLoading ? `<p class="loading-state" role="status">${sourceVisible ? h('正在本地识别文字…') : h('正在读取截图文字…')}</p>` : ocrError ? `<p role="alert"></p>` : !ocrText ? `<p role="status">${h('未识别到文字，可调整选区后重新识别')}</p>` : '';
  ocrPanel.innerHTML = sourceVisible
    ? `<header><strong>${h('识别文字（本地）')}</strong><div class="ocr-panel-actions">${ocrText ? `<button type="button" data-do="translate-result" ${!aiEnabled || translating ? 'disabled' : ''}>${h('翻译')} <span class="settings-ai-badge">AI</span></button><button type="button" data-do="copy-text">${h('复制文字')}</button>` : ocrError ? `<button type="button" data-do="retry-ocr">${h('重新识别')}</button>` : ''}${closeButton}</div></header>${loading}${ocrText ? `<textarea readonly aria-label="${h('截图中的文字')}" spellcheck="false"></textarea>` : ''}`
    : '';
  const result = ocrPanel.querySelector('textarea'); if (result) result.value = ocrText;
  const error = ocrPanel.querySelector('[role=alert]'); if (error) error.textContent = ocrError;
  if (translateRequested) {
    const section = document.createElement('div'); section.className = 'capture-translation';
    section.innerHTML = `<header><strong>${h('译文')} <span class="settings-ai-badge">AI</span></strong><div class="ocr-panel-actions">${translatedText ? `<button type="button" data-do="copy-translation">${h('复制译文')}</button>` : translationError ? `<button type="button" data-do="translate-result">${h('重试翻译')}</button>` : ocrError && !sourceVisible ? `<button type="button" data-do="retry-ocr">${h('重新识别')}</button>` : ''}${sourceVisible ? '' : closeButton}</div></header>${!sourceVisible && (ocrLoading || ocrError || !ocrText) ? loading : translating ? `<p class="loading-state" role="status">${h('正在翻译…')}</p>` : translationError ? '<p role="alert"></p>' : translatedText ? `<textarea readonly aria-label="${h('译文')}" spellcheck="false"></textarea>` : ''}`;
    const output = section.querySelector('textarea'); if (output) output.value = translatedText;
    const failure = section.querySelector('[role=alert]'); if (failure) failure.textContent = ocrError || translationError;
    ocrPanel.append(section);
  }
  positionBar();
}
function invalidateOcr() {
  translationController?.abort(); translationController = undefined;
  translatedText = ''; translationError = ''; translating = false;
  ++ocrRevision; clearTimeout(ocrTimer); ocrQueued = false; ocrText = ''; ocrError = ''; ocrLoading = false;
  ocrPanel.hidden = true;
}
function scheduleOcr(manual = false) {
  if (recording) return;
  if (manual) { ocrOpen = true; ocrDismissed = false; }
  if (!manual && !ocrDismissed) { sourceVisible ||= autoOcr; translateRequested ||= autoTranslate; }
  const wanted = sourceVisible || translateRequested;
  invalidateOcr();
  if (!wanted || !region || region.width < 2 || region.height < 2) { ocrOpen = false; renderOcr(); return; }
  ocrOpen = true; ocrLoading = true; renderOcr();
  ocrTimer = window.setTimeout(() => { ocrQueued = true; void runOcr(); }, manual ? 0 : 450);
}
async function runOcr() {
  if (ocrRunning || !ocrQueued || !region || activePointerId !== null || completing) return;
  ocrQueued = false; ocrRunning = true; const revision = ocrRevision;
  try {
    const blob = await png();
    ocrModule ??= await import('./capture-ocr');
    const text = await ocrModule.recognizeLocal(blob);
    if (revision === ocrRevision) ocrText = text;
  } catch (error) {
    if (revision === ocrRevision) ocrError = t('本地文字识别失败：{0}', [String(error)]);
  } finally {
    ocrRunning = false;
    if (revision === ocrRevision) {
      ocrLoading = false; renderOcr();
      if (ocrText && aiEnabled && translateRequested) void runTranslation(ocrText, revision);
    }
    if (ocrQueued) void runOcr();
  }
}
async function runTranslation(text: string, revision: number) {
  const controller = new AbortController(); translationController = controller;
  translating = true; translationError = ''; translatedText = ''; renderOcr();
  try {
    const result = await translateCaptureText(text, controller.signal);
    if (!controller.signal.aborted && revision === ocrRevision) translatedText = result;
  } catch (error) {
    if (!controller.signal.aborted && revision === ocrRevision) translationError = t('翻译失败：{0}', [String(error)]);
  } finally {
    if (!controller.signal.aborted && revision === ocrRevision) { translating = false; translationController = undefined; renderOcr(); }
  }
}
function drawMark(context: CanvasRenderingContext2D, mark: Mark) {
  const a = mark.points[0], b = mark.points.at(-1)!;
  context.save(); context.strokeStyle = context.fillStyle = mark.color; context.lineWidth = mark.width; context.lineCap = 'round'; context.lineJoin = 'round';
  const r = rect(a, b);
  if (mark.kind === 'mosaic') {
    if (r.width >= 1 && r.height >= 1) {
      const pixel = document.createElement('canvas'); pixel.width = Math.max(1, Math.ceil(r.width / 18)); pixel.height = Math.max(1, Math.ceil(r.height / 18));
      pixel.getContext('2d')!.drawImage(image!, r.x, r.y, r.width, r.height, 0, 0, pixel.width, pixel.height);
      context.imageSmoothingEnabled = false; context.drawImage(pixel, r.x, r.y, r.width, r.height);
    }
  } else if (mark.kind === 'text') {
    context.font = `600 ${mark.width * 5 + 16}px "Microsoft YaHei", sans-serif`; context.textBaseline = 'top';
    mark.text?.split('\n').forEach((line, i) => context.fillText(line, a.x, a.y + i * (mark.width * 5 + 22)));
  } else if (mark.kind === 'step') {
    const radius = mark.width * 2 + 14; context.beginPath(); context.arc(a.x, a.y, radius, 0, Math.PI * 2); context.fill();
    context.fillStyle = '#fff'; context.font = `bold ${radius}px sans-serif`; context.textAlign = 'center'; context.textBaseline = 'middle'; context.fillText(mark.text ?? '1', a.x, a.y);
  } else if (mark.kind === 'arrow') {
    const length = Math.hypot(b.x - a.x, b.y - a.y);
    if (length >= 2) {
      const ux = (b.x - a.x) / length, uy = (b.y - a.y) / length;
      const head = Math.min(mark.width * 3.5 + 5, length * .6), half = Math.min(mark.width * 1.65 + 1, length * .26);
      const base = { x: b.x - head * ux, y: b.y - head * uy };
      context.lineWidth = Math.min(mark.width, length * .2);
      context.beginPath(); context.moveTo(a.x, a.y); context.lineTo(base.x, base.y); context.stroke();
      context.beginPath(); context.moveTo(b.x, b.y); context.lineTo(base.x - half * uy, base.y + half * ux);
      context.lineTo(base.x + half * uy, base.y - half * ux); context.closePath(); context.fill();
    }
  } else if (mark.kind === 'pen' && mark.points.length === 1) {
    context.beginPath(); context.arc(a.x, a.y, mark.width / 2, 0, 2 * Math.PI); context.fill();
  } else {
    context.beginPath();
    if (mark.kind === 'rectangle') context.rect(r.x, r.y, r.width, r.height);
    else if (mark.kind === 'ellipse') context.ellipse(r.x + r.width / 2, r.y + r.height / 2, r.width / 2, r.height / 2, 0, 0, 2 * Math.PI);
    else {
      context.moveTo(a.x, a.y); mark.points.slice(1).forEach(p => context.lineTo(p.x, p.y));
    }
    context.stroke();
  }
  context.restore();
}
function paint(output = false) {
  if (!image) return;
  ctx.clearRect(0, 0, canvas.width, canvas.height); ctx.drawImage(image, 0, 0);
  ctx.save();
  if (region) { ctx.beginPath(); ctx.rect(region.x, region.y, region.width, region.height); ctx.clip(); }
  marks.forEach(m => drawMark(ctx, m)); if (draft) drawMark(ctx, draft); ctx.restore();
  if (output) return;
  ctx.fillStyle = '#09132188';
  if (region) {
    const r = region; ctx.fillRect(0, 0, canvas.width, r.y); ctx.fillRect(0, r.y + r.height, canvas.width, canvas.height - r.y - r.height); ctx.fillRect(0, r.y, r.x, r.height); ctx.fillRect(r.x + r.width, r.y, canvas.width - r.x - r.width, r.height);
    const s = scale(); border.hidden = false; Object.assign(border.style, { left: `${r.x / s.x}px`, top: `${r.y / s.y}px`, width: `${r.width / s.x}px`, height: `${r.height / s.y}px` });
    border.innerHTML = `<span class="selection-size">${Math.round(r.width)} × ${Math.round(r.height)}</span>${['nw','n','ne','e','se','s','sw','w'].map(h => `<i class="handle ${h}" data-handle="${h}"></i>`).join('')}`;
    border.classList.add('editable');
  } else border.hidden = true;
  hint.textContent = recording ? t("框选录制区域 · 拖动内部移动，边缘调整 · Enter 开始 · Esc 取消") : t("拖动框选 · V 调整选区 · Ctrl+Z 撤销 · Enter 完成 · Esc 取消");
  positionBar();
}
function commitText() {
  if (textPoint && textInput.value.trim()) { marks.push({ kind: 'text', points: [textPoint], color, width: thickness, text: textInput.value }); redo = []; }
  textInput.hidden = true; textInput.value = ''; textPoint = null;
}
root.addEventListener('pointerdown', e => {
  if (!image || toolbar || counting || completing || (e.target as HTMLElement).closest('.capture-actions,.capture-ocr,.annotation-text,.capture-hint')) return;
  if (e.button !== 0) return;
  commitText(); invalidateOcr(); const p = point(e); const target = e.target as HTMLElement;
  if (tool === 'select' || !region || target.dataset.handle) {
    drag = { start: p, original: region ? { ...region } : null, operation: target.dataset.handle ?? (region && inside(p, region) ? 'move' : 'new') };
    if (drag.operation === 'new') region = { ...p, width: 0, height: 0 };
  } else if (inside(p, region)) {
    if (tool === 'text') {
      e.preventDefault();
      textPoint = p; textInput.hidden = false; textInput.style.left = `${Math.min(e.clientX, innerWidth - 300)}px`; textInput.style.top = `${Math.min(e.clientY, innerHeight - 100)}px`; textInput.style.color = color; textInput.focus(); return;
    }
    draft = { kind: tool, points: [p], color, width: thickness };
    if (tool === 'step') { draft.text = String(marks.filter(m => m.kind === 'step').length + 1); marks.push(draft); draft = null; redo = []; }
  }
  activePointerId = e.pointerId;
  root.setPointerCapture(e.pointerId); paint();
});
function movePointer(e: PointerEvent) {
  if (e.pointerId !== activePointerId) return;
  if (!drag && !draft) return;
  const p = point(e);
  if (drag) {
    const r = drag.original, op = drag.operation;
    if (op === 'new' || !r) region = rect(drag.start, endpoint('rectangle', drag.start, p, {x:0,y:0,width:canvas.width,height:canvas.height}, e.shiftKey));
    else if (op === 'move') region = { ...r, x: Math.max(0, Math.min(canvas.width - r.width, r.x + p.x - drag.start.x)), y: Math.max(0, Math.min(canvas.height - r.height, r.y + p.y - drag.start.y)) };
    else { const a = { x: r.x, y: r.y }, b = { x: r.x + r.width, y: r.y + r.height }; if (op.includes('w')) a.x = p.x; if (op.includes('e')) b.x = p.x; if (op.includes('n')) a.y = p.y; if (op.includes('s')) b.y = p.y; region = rect(a, b); }
  } else if (draft && region) {
    const end = endpoint(draft.kind, draft.points[0], p, region, e.shiftKey);
    if (draft.kind === 'pen') draft.points.push(end); else draft.points = [draft.points[0], end];
  }
  paint();
}
root.addEventListener('pointermove', movePointer);
function release(e: PointerEvent) {
  // Toolbar pointerup events must preserve their buttons until click fires.
  if (e.pointerId !== activePointerId) return;
  if (e.type === 'pointerup') movePointer(e);
  activePointerId = null;
  if (root.hasPointerCapture(e.pointerId)) root.releasePointerCapture(e.pointerId);
  if (e.type === 'pointercancel') { if (drag) region = drag.original; draft = null; }
  drag = null;
  if (draft) {
    const a = draft.points[0], b = draft.points.at(-1)!;
    const visible = draft.kind === 'pen' || (draft.kind === 'arrow' ? Math.hypot(b.x-a.x,b.y-a.y)>=2 : Math.abs(b.x-a.x)>=1 && Math.abs(b.y-a.y)>=1);
    if (visible) { marks.push(draft); redo = []; } draft = null;
  }
  if (region && (region.width < 2 || region.height < 2)) region = null;
  renderBar(); paint(); scheduleOcr();
}
root.addEventListener('pointerup', release); root.addEventListener('pointercancel', release);
async function png(): Promise<Blob> {
  commitText(); if (!region) throw new Error(t("请先框选区域")); paint(true);
  const output = document.createElement('canvas'); output.width = Math.round(region.width); output.height = Math.round(region.height);
  output.getContext('2d')!.drawImage(canvas, Math.round(region.x), Math.round(region.y), output.width, output.height, 0, 0, output.width, output.height); paint();
  return new Promise((resolve, reject) => output.toBlob(blob => blob ? resolve(blob) : reject(new Error(t("生成图片失败"))), 'image/png'));
}
async function saveAs() {
  if (!region || recording || completing || counting) return;
  completing = true;
  bar.setAttribute('aria-busy', 'true');
  try {
    const blob = await png();
    const saved = await invoke<string | null>('get_setting', { key: 'capture_preferences' });
    let directory = '';
    try { const preferences = JSON.parse(saved ?? '{}'); if (typeof preferences?.screenshotDirectory === 'string') directory = preferences.screenshotDirectory; } catch { /* Use the system default folder for invalid preferences. */ }
    const name = t('截图-{0}.png', [new Date().toLocaleString('sv-SE').replace(/[: ]/g, '-')]);
    let destination = await pickSave({ purpose: 'capture-export', title: t('另存截图'), defaultPath: directory ? await join(directory, name) : name, filters: [{ name: 'PNG', extensions: ['png'] }] });
    if (!destination) return;
    if (!/\.[^\\/.]+$/.test(destination)) destination += '.png';
    if (!/\.png$/i.test(destination)) throw new Error(t('请使用 .png 文件扩展名'));
    const id = await invoke<string>('begin_tool_export', { path: destination });
    try {
      for (let start = 0; start < blob.size; start += 1024 * 1024) await invoke('append_tool_export', new Uint8Array(await blob.slice(start, start + 1024 * 1024).arrayBuffer()), { headers: { 'x-export-id': id } });
      await invoke('finish_tool_export', { id, discard: false });
    } catch (error) { await invoke('finish_tool_export', { id, discard: true }).catch(() => {}); throw error; }
    hint.textContent = t('图片已保存到：{0}', [destination]);
  } catch (error) {
    hint.textContent = t('截图保存失败：{0}', [String(error)]);
  } finally {
    completing = false;
    bar.removeAttribute('aria-busy');
    if (ocrQueued) void runOcr();
  }
}
async function copyAndClose() {
  if (!region || completing || counting) return;
  completing = true;
  try {
    commitText();
    const blob = await png();
    await navigator.clipboard.write([new ClipboardItem({'image/png': blob})]);
    localStorage.setItem(`capture-region-${canvas.width}x${canvas.height}`,JSON.stringify(region));
    invalidateOcr();
    await emit('capture-copied');
  } finally { completing = false; }
}
async function done(pin = false) {
  if (!region || completing || counting) return;
  invalidateOcr();
  commitText();
  localStorage.setItem(`capture-region-${canvas.width}x${canvas.height}`, JSON.stringify(region));
    completing = true;
    hint.textContent = t("正在生成截图…");
    try {
      const blob = await png(); const output = await invoke<string>('new_capture_draft', { extension: 'png' });
      const id = await invoke<string>('begin_tool_export', { path: output });
      try {
        for (let start = 0; start < blob.size; start += 1024 * 1024) await invoke('append_tool_export', new Uint8Array(await blob.slice(start, start + 1024 * 1024).arrayBuffer()), { headers: { 'x-export-id': id } });
        await invoke('finish_tool_export', { id, discard: false });
      } catch (e) { await invoke('finish_tool_export', { id, discard: true }).catch(() => {}); throw e; }
      if (pin) {
        await invoke('pin_capture', { path: output, bounds: { x: region.x / canvas.width, y: region.y / canvas.height, width: region.width / canvas.width, height: region.height / canvas.height } });
      }
      // The main window owns the draft and closes this one-shot editor.
      await emit('capture-finished', { path: output, pinned: pin });
    } finally { completing = false; }
}
async function action(a: string) {
  if (completing && !toolbar) return;
  if (!image && a !== 'cancel') return;
  commitText();
  if (a === 'cancel') { invalidateOcr(); await emit('capture-cancel'); return; }
  if (a === 'copy-text') { await navigator.clipboard.writeText(ocrText); hint.textContent = t('文字已复制'); return; }
  if (a === 'copy-translation') { await navigator.clipboard.writeText(translatedText); hint.textContent = t('文字已复制'); return; }
  if (a === 'translate' && aiEnabled) { sourceVisible = false; translateRequested = true; scheduleOcr(true); return; }
  if (a === 'translate-result' && aiEnabled && ocrText && !translating) { translateRequested = true; void runTranslation(ocrText, ocrRevision); return; }
  if (a === 'ocr' || a === 'retry-ocr') { if (a === 'ocr') { sourceVisible = true; translateRequested = false; } scheduleOcr(true); return; }
  if (a === 'close-ocr') { ocrOpen = false; sourceVisible = false; ocrDismissed = true; translateRequested = false; invalidateOcr(); renderOcr(); return; }
  if (a === 'done') { if(recording) await done(); else await copyAndClose(); return; }
  if (a === 'pin' && !recording) { await done(true); return; }
  if (a === 'save' && !recording) { await saveAs(); return; }
  if (a === 'copy' && !recording) { await copyAndClose(); return; }
  if (a === 'full') region = { x: 0, y: 0, width: canvas.width, height: canvas.height };
  if (a === 'last') { const saved = localStorage.getItem(`capture-region-${canvas.width}x${canvas.height}`); if (saved) region = JSON.parse(saved); }
  if (a === 'undo' && marks.length) redo.push(marks.pop()!);
  if (a === 'redo' && redo.length) marks.push(redo.pop()!);
  if (names.some(([k]) => k === a)) tool = a as Kind;
  renderBar(); paint();
  if (['full', 'last', 'undo', 'redo'].includes(a)) scheduleOcr();
}
root.addEventListener('click', e => {
  let a = (e.target as HTMLElement).closest<HTMLElement>('[data-do]')?.dataset.do;
  if (a === tool && tool !== 'select') a = 'select';
  if (a) void action(a).catch(error => { hint.textContent = String(error); });
});
bar.addEventListener('change', e => { const el = e.target as HTMLInputElement; if (el.id === 'color') color = el.value; if (el.id === 'width') thickness = Number(el.value); });
document.addEventListener('keydown', e => {
  if (!sessionId) return;
  if ((e.target as HTMLElement).closest('.capture-ocr') && e.key !== 'Escape') return;
  if (e.target === textInput) { if (e.key === 'Escape' || (e.key === 'Enter' && (e.ctrlKey || e.metaKey))) { e.preventDefault(); commitText(); renderBar(); paint(); scheduleOcr(); } return; }
  if (tool === 'select' && region && !drag && !draft && !e.ctrlKey && !e.metaKey && ['ArrowLeft','ArrowUp','ArrowRight','ArrowDown'].includes(e.key)) {
    e.preventDefault(); const step = e.shiftKey ? 10 : 1;
    const dx = e.key === 'ArrowLeft' ? -step : e.key === 'ArrowRight' ? step : 0;
    const dy = e.key === 'ArrowUp' ? -step : e.key === 'ArrowDown' ? step : 0;
    region = {...region,x:Math.max(0,Math.min(canvas.width-region.width,region.x+dx)),y:Math.max(0,Math.min(canvas.height-region.height,region.y+dy))};
    paint(); scheduleOcr(); return;
  }
  let a = '';
  if (e.key === 'Escape') {
    a = 'cancel';
  }
  if (e.key === 'Enter') a = 'done';
  if (e.ctrlKey || e.metaKey) { if (e.key.toLowerCase() === 'z') a = e.shiftKey ? 'redo' : 'undo'; if (e.key.toLowerCase() === 'c') a = 'copy'; if (e.key.toLowerCase() === 'y') a = 'redo'; }
  else if (!recording) a = ({v:'select',p:'pen',a:'arrow',r:'rectangle',o:'ellipse',t:'text',m:'mosaic',n:'step'} as Record<string,string>)[e.key.toLowerCase()] ?? a;
  if (!recording && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') a = 'save';
  if (a) { e.preventDefault(); void action(a).catch(error => { hint.textContent = String(error); }); }
});
window.addEventListener('resize', () => { if (!toolbar && image) paint(); });
async function startSession(session: CaptureSession) {
  sessionId = session.id;
  if (!recording) dock.replaceChildren(bar, ocrPanel);
  root.replaceChildren(canvas, border, recording ? bar : dock, hint, textInput);
  try {
  setLocale(await invoke<string | null>('get_setting', { key: 'ui_language' }));
  if (!recording) {
    try {
      const saved = await invoke<string | null>('get_setting', { key: 'capture_preferences' });
      const preferences = JSON.parse(saved ?? '{}');
      const textPreferences = captureTextPreferences(preferences);
      autoOcr = textPreferences.autoOcr;
      const features = await invoke<string | null>('get_setting', { key: 'feature_visibility' });
      aiEnabled = JSON.parse(features ?? '{}')?.aiChat !== false;
      autoTranslate = textPreferences.autoTranslate && aiEnabled;
    } catch { autoOcr = false; autoTranslate = false; }
  }
  if (sessionId !== session.id) return;
  textInput.placeholder = t('输入文字，Ctrl+Enter 确认');
  const bytes=await invoke<ArrayBuffer>('read_capture_draft',{path:session.path});
  if (sessionId !== session.id) return;
  const decoded = await createImageBitmap(new Blob([bytes],{type:'image/png'}));
  if (sessionId !== session.id) { decoded.close(); return; }
  image = decoded;
  document.body.setAttribute('data-capture-active', '');
  canvas.width = image.width; canvas.height = image.height; renderBar(); paint();
  if (sessionId !== session.id) return;
  await invoke('capture_window_ready');
  } catch (error) {
    if (sessionId !== session.id) return;
    console.error('Capture session failed', error);
    await emit('capture-cancel');
  }
}

async function initialize() {
  const path = new URLSearchParams(location.search).get('path');
  if (!path) throw new Error('Missing system screenshot');
  await startSession({id: path, path});
}
void initialize().catch(error => { console.error('Capture initialization failed', error); void emit('capture-cancel'); });
window.addEventListener('beforeunload', () => { invalidateOcr(); ocrModule?.disposeOcr(); });
window.addEventListener('storage', event => {
  if (event.key !== 'ui_language') return;
  setLocale(event.newValue);
  textInput.placeholder = t('输入文字，Ctrl+Enter 确认');
  if (!toolbar && image && !counting && !completing) { renderBar(); paint(); }
  if (!recording) renderOcr();
});
