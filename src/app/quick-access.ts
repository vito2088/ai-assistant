import { escapeHtml as esc, h, t } from '../shared/i18n';
import { svgIcon } from '../shared/icons';
import { favoriteProjects, type Project } from '../features/workbench/project-view';

type Option = { label: string; detail?: string; icon: string; open: () => void };

function panel(title: string) {
  const dialog = document.createElement('dialog');
  dialog.className = 'entry-dialog quick-access';
  dialog.setAttribute('aria-label', title);
  dialog.innerHTML = `<header class="entry-dialog-header"><strong>${esc(title)}</strong>
    <button class="icon-button" aria-label="${h('关闭')}">${svgIcon('close')}</button></header>`;
  dialog.querySelector('button')!.onclick = () => dialog.close();
  dialog.onclose = () => dialog.remove();
  document.body.append(dialog);
  return dialog;
}

export function chooseAction(title: string, items: Option[], searchable = true) {
  const dialog = panel(title);
  dialog.insertAdjacentHTML('beforeend', `<div class="quick-content">
    ${searchable ? `<label class="search-field">${svgIcon('search')}<input type="search" autofocus aria-label="${esc(title)}" placeholder="${h('搜索项目、工具或页面')}"></label>` : ''}
    <div class="quick-list"></div></div>`);
  const search = dialog.querySelector('input');
  const list = dialog.querySelector<HTMLElement>('.quick-list')!;
  let index = 0;
  const highlight = (next: number) => {
    list.children[index]?.classList.remove('active');
    index = next;
    const row = list.children[index];
    row?.classList.add('active');
    row?.scrollIntoView({ block: 'nearest' });
  };
  const filter = () => {
    const query = search?.value.toLowerCase().trim() ?? '';
    list.replaceChildren();
    for (const item of items) {
      if (!`${item.label} ${item.detail || ''}`.toLowerCase().includes(query)) continue;
      const button = document.createElement('button');
      button.innerHTML = `${item.icon}<span>${esc(item.label)}</span><small>${esc(item.detail ?? '')}</small>`;
      button.onclick = () => { dialog.close(); item.open(); };
      list.append(button);
    }
    if (!list.children.length) list.textContent = t('没有找到匹配项');
    if (search) highlight(0);
  };
  if (search) {
    search.oninput = filter;
    search.onkeydown = event => {
      const count = list.children.length;
      if (event.isComposing || !count) return;
      if (event.key === 'Enter') (list.children[index] as HTMLElement)?.click();
      if (['ArrowDown', 'ArrowUp'].includes(event.key)) {
        event.preventDefault();
        highlight((index + (event.key === 'ArrowDown' ? 1 : -1) + count) % count);
      }
    };
  }
  filter();
  dialog.showModal();
}

export function readFavorites(computer: string): number[] | undefined {
  try {
    const value = JSON.parse(localStorage.getItem('favorite-projects:' + computer) ?? 'null');
    if (Array.isArray(value)) return [...new Set<number>(value.filter(Number.isInteger))];
  } catch { /* Use recently opened projects until the user pins a selection. */ }
}

export function manageFavorites(computer: string, projects: Project[], saved: () => void) {
  const dialog = panel(t('管理常用项目'));
  const selected = new Set(favoriteProjects(projects, readFavorites(computer)).map(item => item.id));
  dialog.insertAdjacentHTML('beforeend', `<form class="quick-content">
    <p>${h('最多选择 3 个项目，按勾选顺序显示')}</p>
    <div class="quick-list">${projects.map(item => `<label><input type="checkbox" value="${item.id}" ${selected.has(item.id) ? 'checked' : ''}>
      <span>${esc(item.name)}</span><small>${esc(item.target)}</small></label>`).join('')}</div>
    <div class="form-actions"><button type="button" class="text-button">${h('跟随最近打开')}</button>
    <button class="primary small">${h('保存')}</button></div></form>`);
  const sync = () => dialog.querySelectorAll<HTMLInputElement>('input').forEach(input => {
    input.disabled = selected.size >= 3 && !input.checked;
  });
  sync();
  const form = dialog.querySelector('form')!;
  form.onchange = event => {
    const input = event.target as HTMLInputElement;
    if (input.checked) selected.add(Number(input.value));
    else selected.delete(Number(input.value));
    sync();
  };
  const key = 'favorite-projects:' + computer;
  form.onsubmit = event => {
    event.preventDefault();
    localStorage.setItem(key, JSON.stringify([...selected]));
    dialog.close();
    saved();
  };
  form.querySelector('button')!.onclick = () => {
    localStorage.removeItem(key);
    dialog.close();
    saved();
  };
  dialog.showModal();
}
