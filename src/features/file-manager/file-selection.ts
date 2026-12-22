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
      if (!event.altKey && !event.ctrlKey && !event.shiftKey && (event.key === 'ArrowUp' || event.key === 'ArrowDown')) {
        const rows = this.rows();
        if (!rows.length) return;
        event.preventDefault();
        const index = rows.findIndex(({ entry }) => this.has(entry));
        const next = event.key === 'ArrowDown' ? Math.min(index + 1, rows.length - 1)
          : index < 0 ? rows.length - 1 : Math.max(0, index - 1);
        this.host.focus({ preventScroll: true });
        this.select(rows[next].entry);
        rows[next].row.scrollIntoView({ block: 'nearest' });
      } else if (event.ctrlKey && event.key.toLowerCase() === 'a' && this.rows().length) {
        event.preventDefault();
        this.selectAll();
      } else if (event.key === 'Escape' && this.chosen.size) this.clear();
    });
  }

  get items() { return this.entries().filter(entry => this.chosen.has(entry.path)); }
  get dragging() { return !!(this.drag?.box || this.drag?.touch); }
  has(entry: FileEntry) { return this.chosen.has(entry.path); }

  select(entry: FileEntry) {
    this.chosen = new Set([entry.path]);
    this.anchor = entry.path;
    this.render();
  }

  private selectAll() {
    this.chosen = new Set(this.rows().map(({ entry }) => entry.path));
    this.anchor = undefined;
    this.render();
  }

  clear() {
    this.chosen.clear();
    this.anchor = undefined;
    this.render();
  }

  render() {
    const rows = this.rows();
    // A filter or refresh must never leave hidden paths in a later batch operation.
    const visible = new Set(rows.map(({ entry }) => entry.path));
    for (const path of this.chosen) if (!visible.has(path)) this.chosen.delete(path);
    if (this.anchor && !visible.has(this.anchor)) this.anchor = undefined;
    const all = this.host.querySelector<HTMLInputElement>('[data-file-all]');
    if (all) {
      all.checked = rows.length > 0 && this.chosen.size === rows.length;
      all.indeterminate = this.chosen.size > 0 && !all.checked;
    }
    for (const { row, entry } of rows) {
      const selected = this.has(entry);
      row.classList.toggle('files-selected', selected);
      const input = row.querySelector<HTMLInputElement>('input[data-file-select]');
      if (input) input.checked = selected;
    }
    this.change();
  }

  reveal(name: string) {
    const match = this.rows().find(({ entry }) => entry.name === name);
    if (!match) return false;
    this.select(match.entry);
    match.row.scrollIntoView({ block: 'nearest' });
    return true;
  }

  revealMany(names: string[]) {
    const wanted = new Set(names);
    const matches = this.rows().filter(({ entry }) => wanted.has(entry.name));
    if (!matches.length) return;
    this.chosen = new Set(matches.map(({ entry }) => entry.path));
    this.anchor = matches[0].entry.path;
    this.render();
    matches[0].row.scrollIntoView?.({ block: 'nearest' });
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
    if (target.matches('[data-file-all]')) {
      if ((target as HTMLInputElement).checked) this.selectAll();
      else this.clear();
      return;
    }
    const row = target.closest<HTMLElement>('tr[data-file-index]');
    const entry = this.entries()[Number(row?.dataset.fileIndex)];
    if (!entry) {
      if (!target.closest('button, input') && !event.ctrlKey) this.clear();
      return;
    }
    const checkbox = target.matches('[data-file-select]');
    if (target.closest('button')) return;
    if (!checkbox) this.host.focus({ preventScroll: true });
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
