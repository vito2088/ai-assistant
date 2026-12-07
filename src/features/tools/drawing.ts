import { captureIcon } from '../capture/capture-icons';
import { getLocale, h, t } from '../../shared/i18n';
import './drawing.css';

const width = 1280;
const height = 800;
const tools = {
  pen: '画笔',
  eraser: '橡皮擦',
  line: '直线',
  rectangle: '矩形',
  ellipse: '椭圆',
} as const;

type DrawingToolId = keyof typeof tools;
type Point = { x: number; y: number };
type Mark = { tool: DrawingToolId; color: string; size: number; points: Point[] };
type Step = Mark | 'clear';

function makeCanvas() {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  return canvas;
}

function samePoint(a: Point, b: Point) { return a.x === b.x && a.y === b.y; }
function isFreehand(tool: DrawingToolId) { return tool === 'pen' || tool === 'eraser'; }

function applyStep(context: CanvasRenderingContext2D, step: Step) {
  if (step === 'clear') {
    context.fillStyle = '#ffffff';
    context.fillRect(0, 0, width, height);
    return;
  }
  const { tool, color, size, points } = step;
  const first = points[0];
  const last = points[points.length - 1];
  context.strokeStyle = context.fillStyle = tool === 'eraser' ? '#ffffff' : color;
  context.lineCap = 'round';
  context.lineJoin = 'round';
  context.lineWidth = size;
  context.beginPath();
  if (points.length === 1) {
    if (isFreehand(tool)) {
      context.arc(first.x, first.y, size / 2, 0, Math.PI * 2);
      context.fill();
    }
    return;
  }
  const dx = last.x - first.x;
  const dy = last.y - first.y;
  if (tool === 'rectangle') {
    context.rect(first.x, first.y, dx, dy);
  } else if (tool === 'ellipse' && dx && dy) {
    context.ellipse(first.x + dx / 2, first.y + dy / 2, Math.abs(dx / 2), Math.abs(dy / 2), 0, 0, Math.PI * 2);
  } else {
    context.moveTo(first.x, first.y);
    for (const point of points.slice(1)) context.lineTo(point.x, point.y);
  }
  context.stroke();
}

export class DrawingTool {
  private panel?: HTMLElement;
  private canvas?: HTMLCanvasElement;
  private context?: CanvasRenderingContext2D;
  private committed?: CanvasRenderingContext2D;
  private locale = '';
  private tool: DrawingToolId = 'pen';
  private color = '#29223a';
  private size = 6;
  private steps: Step[] = [];
  private cursor = 0;
  private active?: { pointerId: number; mark: Mark };
  private saving = false;

  constructor(private exportPng: (blob: Blob) => Promise<boolean>, private toast: (text: string) => void) {}

  mount(slot: HTMLElement | null) {
    if (!slot) {
      this.finishStroke();
      return;
    }
    if (!this.panel) this.createPanel();
    const panel = this.panel!;
    if (this.locale !== getLocale()) this.renderPanel(panel);
    if (panel.parentElement === slot) return;
    slot.append(panel);
    // The app may render during a drag, for example when an AI task finishes.
    if (this.active) {
      try { this.canvas!.setPointerCapture(this.active.pointerId); }
      catch { this.finishStroke(); }
    }
  }

  private createPanel() {
    this.panel = document.createElement('div');
    this.panel.className = 'drawing-tool';
    const canvas = makeCanvas();
    this.canvas = canvas;
    this.context = canvas.getContext('2d')!;
    this.committed = makeCanvas().getContext('2d')!;
    applyStep(this.committed, 'clear');
    this.present();
    canvas.tabIndex = 0;
    canvas.addEventListener('pointerdown', event => this.startStroke(event));
    canvas.addEventListener('pointermove', event => this.moveStroke(event));
    canvas.addEventListener('pointerup', event => {
      this.moveStroke(event);
      if (event.pointerId === this.active?.pointerId) this.finishStroke();
    });
    for (const type of ['pointercancel', 'lostpointercapture'] as const) {
      canvas.addEventListener(type, event => {
        if (event.pointerId !== this.active?.pointerId) return;
        if (type === 'pointercancel' || !canvas.hasPointerCapture(event.pointerId)) this.finishStroke();
      });
    }
    this.panel.addEventListener('click', event => {
      const button = (event.target as Element).closest<HTMLButtonElement>('button[data-drawing-action]');
      if (button) this.action(button.dataset.drawingAction!);
    });
    this.panel.addEventListener('input', event => {
      const input = event.target as HTMLInputElement;
      if (input.id === 'drawing-color') this.color = input.value;
      if (input.id === 'drawing-size') {
        this.size = input.valueAsNumber;
        this.panel!.querySelector('output')!.textContent = `${this.size} px`;
      }
    });
    this.panel.addEventListener('keydown', event => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey) return;
      const key = event.key.toLowerCase();
      if (!['z', 'y', 's'].includes(key)) return;
      event.preventDefault();
      this.action(key === 's' ? 'save' : key === 'y' || event.shiftKey ? 'redo' : 'undo');
    });
  }

  private renderPanel(panel: HTMLElement) {
    this.locale = getLocale();
    const button = (action: string, label: string, icon: string, className = '') =>
      `<button type="button" class="drawing-button ${className}" data-drawing-action="${action}">${captureIcon(icon)}<span>${h(label)}</span></button>`;
    panel.innerHTML = `
      <div class="drawing-toolbar">
        <div class="drawing-tools" role="group" aria-label="${h('绘画工具')}">
          ${Object.entries(tools).map(([tool, label]) => `<button type="button" class="drawing-button" data-drawing-action="${tool}" data-drawing-tool>${h(label)}</button>`).join('')}
        </div>
        <label class="drawing-color">${h('画笔颜色')}<input type="color" id="drawing-color" value="${this.color}"></label>
        <label class="drawing-size">${h('线条粗细')}<input type="range" id="drawing-size" min="1" max="48" value="${this.size}"><output for="drawing-size">${this.size} px</output></label>
      </div>
      <div class="drawing-surface"></div>
      <div class="drawing-footer">
        <div class="drawing-history">
          ${button('undo', '撤销', 'undo')}${button('redo', '重做', 'redo')}${button('clear', '清空画布', 'clear')}
        </div>
        ${button('save', '保存 PNG', 'save', 'drawing-primary')}
      </div>`;
    this.canvas!.setAttribute('aria-label', t('绘画画布'));
    panel.querySelector('.drawing-surface')!.append(this.canvas!);
    this.syncControls();
  }

  private point(event: PointerEvent): Point {
    const rect = this.canvas!.getBoundingClientRect();
    return { x: (event.clientX - rect.left) * width / rect.width, y: (event.clientY - rect.top) * height / rect.height };
  }

  private startStroke(event: PointerEvent) {
    if (event.button !== 0 || this.active) return;
    const first = this.point(event);
    const mark: Mark = { tool: this.tool, color: this.color, size: this.size, points: [first] };
    this.canvas!.focus({ preventScroll: true });
    this.canvas!.setPointerCapture(event.pointerId);
    this.active = { pointerId: event.pointerId, mark };
    applyStep(this.context!, mark);
  }

  private moveStroke(event: PointerEvent) {
    if (event.pointerId !== this.active?.pointerId) return;
    const mark = this.active.mark;
    const point = this.point(event);
    const previous = mark.points[mark.points.length - 1];
    if (samePoint(previous, point)) return;
    if (isFreehand(mark.tool)) {
      mark.points.push(point);
      applyStep(this.context!, { ...mark, points: [previous, point] });
    } else {
      mark.points[1] = point;
      this.present();
      applyStep(this.context!, mark);
    }
  }

  private finishStroke() {
    if (!this.active) return;
    const { mark } = this.active;
    this.active = undefined;
    if (isFreehand(mark.tool) || (mark.points.length > 1 && !samePoint(mark.points[0], mark.points[1]))) this.commit(mark);
    else this.present();
  }

  private commit(step: Step) {
    this.steps.length = this.cursor;
    this.steps.push(step);
    this.cursor++;
    applyStep(this.committed!, step);
    this.present();
    this.syncControls();
  }

  private present() { this.context!.drawImage(this.committed!.canvas, 0, 0); }

  private get hasDrawing() { return this.cursor > 0 && this.steps[this.cursor - 1] !== 'clear'; }

  private syncControls() {
    const panel = this.panel!;
    panel.querySelectorAll<HTMLButtonElement>('[data-drawing-tool]').forEach(button => {
      button.setAttribute('aria-pressed', String(button.dataset.drawingAction === this.tool));
    });
    panel.querySelector<HTMLButtonElement>('[data-drawing-action="undo"]')!.disabled = this.cursor === 0;
    panel.querySelector<HTMLButtonElement>('[data-drawing-action="redo"]')!.disabled = this.cursor === this.steps.length;
    panel.querySelector<HTMLButtonElement>('[data-drawing-action="clear"]')!.disabled = !this.hasDrawing;
    const save = panel.querySelector<HTMLButtonElement>('[data-drawing-action="save"]')!;
    save.disabled = this.saving || !this.hasDrawing;
    save.querySelector('span')!.textContent = this.saving ? t('保存中…') : t('保存 PNG');
  }

  private action(action: string) {
    if (this.active) return;
    if (Object.hasOwn(tools, action)) {
      this.tool = action as DrawingToolId;
      this.syncControls();
    } else if (action === 'undo' || action === 'redo') {
      const next = this.cursor + (action === 'undo' ? -1 : 1);
      if (next < 0 || next > this.steps.length) return;
      this.cursor = next;
      const context = this.committed!;
      applyStep(context, 'clear');
      for (let i = 0; i < next; i++) applyStep(context, this.steps[i]);
      this.present();
      this.syncControls();
    } else if (action === 'clear' && this.hasDrawing) {
      this.commit('clear');
    } else if (action === 'save') {
      void this.save();
    }
  }

  private async save() {
    if (this.saving || !this.hasDrawing) return;
    this.saving = true;
    this.syncControls();
    try {
      const blob = await new Promise<Blob>((resolve, reject) => {
        this.committed!.canvas.toBlob(image => image ? resolve(image) : reject(new Error(t('无法生成 PNG'))), 'image/png');
      });
      if (await this.exportPng(blob)) this.toast(t('绘画已保存'));
    } catch (error) {
      this.toast(t('保存绘画失败：{0}', [error instanceof Error ? error.message : String(error)]));
    } finally {
      this.saving = false;
      this.syncControls();
    }
  }
}
