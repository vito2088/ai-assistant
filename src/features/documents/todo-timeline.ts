export type TodoGrouping = 'none' | 'day' | 'week' | 'month';
type Period = Exclude<TodoGrouping, 'none'>;

export function parseTodoGrouping(value: string | null): TodoGrouping {
  return value === 'day' || value === 'week' || value === 'month' ? value : 'none';
}

export function groupTodos<T extends { createdAt: number; scheduledAt?: number | null }>(todos: readonly T[], period: Period, locale: string) {
  const dateFormat = new Intl.DateTimeFormat(locale, { year: 'numeric', month: 'numeric', day: 'numeric' });
  const monthFormat = new Intl.DateTimeFormat(locale, { year: 'numeric', month: 'long' });
  const groups = new Map<number, T[]>();
  for (const todo of todos) {
    const start = new Date(todo.scheduledAt ?? todo.createdAt);
    if (period === 'month') start.setDate(1);
    if (period === 'week') start.setDate(start.getDate() - (start.getDay() + 6) % 7);
    start.setHours(0, 0, 0, 0);
    const key = Number.isFinite(start.getTime()) ? start.getTime() : -Infinity;
    const group = groups.get(key);
    if (group) group.push(todo);
    else groups.set(key, [todo]);
  }

  return [...groups].sort(([a], [b]) => b - a).map(([key, items]) => {
    if (!Number.isFinite(key)) return { id: 'unknown', label: null, items };
    const start = new Date(key);
    const id = String(key);
    if (period === 'month') return { id, label: monthFormat.format(start), items };
    if (period === 'day') return { id, label: dateFormat.format(start), items };
    const end = new Date(key);
    end.setDate(end.getDate() + 6);
    const label = dateFormat.formatRange?.(start, end) ?? `${dateFormat.format(start)} – ${dateFormat.format(end)}`;
    return { id, label, items };
  });
}
