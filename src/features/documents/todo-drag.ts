import type { Todo } from './todo-view';

export function promotedParent(todos: readonly Todo[], id: number) {
  const item = todos.find(todo => todo.id === id);
  if (item?.parentId == null) return undefined;
  return todos.find(todo => todo.id === item.parentId)?.parentId ?? null;
}

type Drag = {
  id: number;
  pointer: number;
  x: number;
  y: number;
  source: HTMLElement;
  list: HTMLElement;
  target?: HTMLElement;
  active: boolean;
  frame?: number;
};

// Use pointer capture so dragging stays inside the list even with native file drops enabled.
export function installTodoDrag(app: HTMLElement, items: () => readonly Todo[], move: (id: number, parentId: number | null) => void) {
  let drag: Drag | undefined;

  function cancel() {
    const state = drag;
    if (!state) return;
    drag = undefined;
    if (state.frame !== undefined) cancelAnimationFrame(state.frame);
    state.target?.classList.remove('todo-drop-active', 'todo-promote');
    state.source.classList.remove('todo-drag-source');
    app.classList.remove('todo-dragging');
    if (app.hasPointerCapture(state.pointer)) app.releasePointerCapture(state.pointer);
  }

  function update(state: Drag, x: number, y: number) {
    const bounds = state.list.getBoundingClientRect();
    const source = state.source.getBoundingClientRect();
    const left = x < state.x - 22 && x >= source.left - 48 && y >= source.top && y <= source.bottom
      && promotedParent(items(), state.id) !== undefined;
    const hit = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-todo-drop]');
    const target = left ? state.source : hit && hit !== state.source && app.contains(hit) ? hit : undefined;
    if (state.target !== target) {
      state.target?.classList.remove('todo-drop-active', 'todo-promote');
      state.target = target;
      target?.classList.add('todo-drop-active');
      if (left) target?.classList.add('todo-promote');
    }
    if (state.frame !== undefined) cancelAnimationFrame(state.frame);
    state.frame = undefined;
    if (x < bounds.left || x > bounds.right || y < bounds.top || y > bounds.bottom) return;
    const delta = y < bounds.top + 24 ? -8 : y > bounds.bottom - 24 ? 8 : 0;
    if (delta) state.frame = requestAnimationFrame(() => {
      const previous = state.list.scrollTop;
      state.list.scrollTop += delta;
      if (drag === state && previous !== state.list.scrollTop) update(state, x, y);
    });
  }

  app.addEventListener('pointerdown', event => {
    const handle = (event.target as Element).closest<HTMLElement>('[data-todo-drag]');
    if (!handle || drag || event.button !== 0 || !event.isPrimary) return;
    const source = handle.closest<HTMLElement>('[data-todo-drop]')!;
    const list = source.closest<HTMLElement>('.scroll-area')!;
    app.setPointerCapture(event.pointerId);
    drag = { id: Number(handle.dataset.todoDrag), pointer: event.pointerId, x: event.clientX, y: event.clientY, source, list, active: false };
  });
  app.addEventListener('pointermove', event => {
    if (!drag || event.pointerId !== drag.pointer) return;
    if (!drag.active) {
      if (Math.hypot(event.clientX - drag.x, event.clientY - drag.y) < 5) return;
      drag.active = true;
      drag.source.classList.add('todo-drag-source');
      app.classList.add('todo-dragging');
    }
    update(drag, event.clientX, event.clientY);
  });
  app.addEventListener('pointerup', event => {
    if (!drag || event.pointerId !== drag.pointer) return;
    const state = drag;
    if (state.active) update(state, event.clientX, event.clientY);
    const drop = state.target?.dataset.todoDrop;
    cancel();
    if (!drop) return;
    const parent = state.target === state.source ? promotedParent(items(), state.id) : drop === 'root' ? null : Number(drop);
    if (parent !== undefined) move(state.id, parent);
  });
  for (const type of ['pointercancel', 'lostpointercapture'] as const) {
    app.addEventListener(type, event => { if (drag?.pointer === event.pointerId) cancel(); });
  }
  window.addEventListener('blur', cancel);
  app.addEventListener('keydown', event => {
    if (event.key === 'Escape') { cancel(); return; }
    const handle = (event.target as Element).closest<HTMLElement>('[data-todo-drag]');
    if (!handle || (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight')) return;
    event.preventDefault();
    const id = Number(handle.dataset.todoDrag);
    if (event.key === 'ArrowLeft') {
      const parent = promotedParent(items(), id);
      if (parent !== undefined) move(id, parent);
    } else {
      const previous = handle.closest('.todo-tree-item')?.previousElementSibling?.querySelector<HTMLElement>('[data-todo-drop]');
      if (previous) move(id, Number(previous.dataset.todoDrop));
    }
  });
  return cancel;
}
