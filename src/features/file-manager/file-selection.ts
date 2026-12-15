import type { FileEntry } from './file-api';

export class FileSelection {
  private chosen = new Set<string>();
  private anchor?: string;
  private drag?: { id: number; x: number; y: number; lastY: number; touch: boolean; start: number; scrolling?: boolean; base: Set<string>; box?: HTMLElement };
  private suppressClick = false;

  constructor(private readonly host: HTMLElement, private readonly entries: () => FileEntry[], private readonly change: () => void) {
    host.tabIndex = 0;
    host.addEventListener('click', event => this.click(event), true);
    host.addEventListener('pointerdown', event => this.pointerDown(event));
    host.addEventListener('pointermove', event => this.pointerMove(event));
    host.addEventListener('pointerup', () => this.finishDrag());
    host.addEventListener('pointercancel', () => this.finishDrag());
    host.addEventListener('keydown', event => {
      if (event.ctrlKey && event.key.toLowerCase() === 'a' && this.rows().length) {
        event.preventDefault();
        this.chosen = new Set(this.rows().map(({ entry }) => entry.path));
        this.render();
      } else if (event.key === 'Escape' && this.chosen.size) this.clear();
    });
  }

  get items() { return this.entries().filter(entry => this.chosen.has(entry.path)); }
  get dragging() { return !!(this.drag?.box || this.drag?.touch); }
  has(entry: FileEntry) { return this.chosen.has(entry.path); }

  clear() {
    this.chosen.clear();
    this.anchor = undefined;
    this.render();
  }

  render() {
    for (const { row, entry } of this.rows()) {
      const selected = this.has(entry);
      row.classList.toggle('files-selected', selected);
      const input = row.querySelector<HTMLInputElement>('input[data-file-select]');
      if (input) input.checked = selected;
    }
    this.change();
  }

  private rows() {
    const entries = this.entries();
    return Array.from(this.host.querySelectorAll<HTMLElement>('tr[data-file-index]')).flatMap(row => {
      const entry = entries[Number(row.dataset.fileIndex)];
      return entry ? [{ row, entry }] : [];
    });
  }

  private click(event: MouseEvent) {
    if (this.suppressClick) {
      this.suppressClick = false;
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    const target = event.target as Element;
    const row = target.closest<HTMLElement>('tr[data-file-index]');
    const entry = this.entries()[Number(row?.dataset.fileIndex)];
    if (!entry) {
      if (!target.closest('button, input') && !event.ctrlKey) this.clear();
      return;
    }
    const checkbox = target.matches('[data-file-select]');
    if (!checkbox && !event.ctrlKey && !event.shiftKey && target.closest('button, input')) return;
    event.stopPropagation();
    if (!checkbox) event.preventDefault();
    if (event.shiftKey && this.anchor) {
      const visible = this.rows().map(({ entry }) => entry.path);
      const first = visible.indexOf(this.anchor);
      const last = visible.indexOf(entry.path);
      if (first >= 0 && last >= 0) {
        if (!event.ctrlKey) this.chosen.clear();
        for (const path of visible.slice(Math.min(first, last), Math.max(first, last) + 1)) this.chosen.add(path);
      }
    } else if (checkbox || event.ctrlKey) {
      if (this.has(entry)) this.chosen.delete(entry.path);
      else this.chosen.add(entry.path);
      this.anchor = entry.path;
    } else {
      this.chosen = new Set([entry.path]);
      this.anchor = entry.path;
    }
    this.render();
  }

  private pointerDown(event: PointerEvent) {
    if (event.button !== 0 || (event.target as Element).closest('button, input') || !this.rows().length) return;
    this.suppressClick = false;
    this.drag = {
      id: event.pointerId, x: event.clientX, y: event.clientY, lastY: event.clientY,
      touch: event.pointerType === 'touch', start: performance.now(),
      base: new Set(event.ctrlKey ? this.chosen : []),
    };
  }

  private pointerMove(event: PointerEvent) {
    const drag = this.drag;
    if (!drag || event.pointerId !== drag.id || (!event.buttons && !drag.touch)) return;
    if (!drag.box) {
      if (!drag.scrolling && Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 5) return;
      if (drag.touch && (drag.scrolling || performance.now() - drag.start < 350)) {
        drag.scrolling = true;
        this.host.scrollTop += drag.lastY - event.clientY;
        drag.lastY = event.clientY;
        return;
      }
      drag.box = document.createElement('div');
      drag.box.className = 'files-selection-box';
      this.host.append(drag.box);
      if (event.isTrusted) this.host.setPointerCapture(drag.id);
    }
    const bounds = this.host.getBoundingClientRect();
    const left = Math.max(bounds.left, Math.min(drag.x, event.clientX));
    const top = Math.max(bounds.top, Math.min(drag.y, event.clientY));
    const right = Math.min(bounds.right, Math.max(drag.x, event.clientX));
    const bottom = Math.min(bounds.bottom, Math.max(drag.y, event.clientY));
    Object.assign(drag.box.style, { left: `${left}px`, top: `${top}px`, width: `${Math.max(0, right - left)}px`, height: `${Math.max(0, bottom - top)}px` });
    this.chosen = new Set(drag.base);
    for (const { row, entry } of this.rows()) {
      const rect = row.getBoundingClientRect();
      if (rect.top < bottom && rect.bottom > top && rect.left < right && rect.right > left) this.chosen.add(entry.path);
    }
    this.render();
  }

  private finishDrag() {
    this.suppressClick = !!(this.drag?.box || this.drag?.scrolling);
    this.drag?.box?.remove();
    this.drag = undefined;
    if (this.suppressClick) setTimeout(() => { this.suppressClick = false; }, 0);
  }
}
