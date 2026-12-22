import { invoke } from '@tauri-apps/api/core';
import { escapeHtml, h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';

export type GitHead = { name: string; detached: boolean };
type GitBranch = { name: string; reference: string; remote: boolean };
type GitBranchList = { head: GitHead; branches: GitBranch[] };

export const gitHeadLabel = (head: GitHead) => head.detached ? t('分离 HEAD · {0}', [head.name]) : head.name;
const gitError = (error: unknown) => t(error instanceof Error ? error.message : String(error));

type FetchResult = { added: number; updated: number; succeeded: boolean; failed: [string, string][] };

export async function fetchUpdates(id: number) {
  const result = await invoke<FetchResult>('project_git_update', { id, action: 'fetch' });
  const errors = result.failed.map(([name, reason]) => `${name} · ${t(reason)}`).join(' / ');
  if (!result.succeeded && !result.added && !result.updated) throw new Error(errors);
  const summary = result.added || result.updated
    ? t('远程分支及标签新增 {0} 项，更新 {1} 项', [result.added, result.updated])
    : t('已获取的远程分支和标签均无变化');
  return errors ? `${summary} · ${errors}` : summary;
}

function branchGroups(choices: GitBranch[], query: string) {
  const words = query.toLowerCase().split(/\s+/);
  const groups = [false, true].map(remote => {
    const matches = [];
    for (const branch of choices) {
      if (branch.remote !== remote) continue;
      const name = branch.name.toLowerCase();
      if (!words.every(word => name.includes(word))) continue;
      const short = remote ? name.slice(name.indexOf('/') + 1) : name;
      const rank = !query || branch.name === query ? 0 : name === words[0] ? 1 : short === words[0] ? 2
        : name.startsWith(words[0]) || short.startsWith(words[0]) ? 3 : 4;
      matches.push({ branch, rank });
    }
    if (query) matches.sort((a, b) => a.rank - b.rank);
    return { remote, label: remote ? t('远程跟踪分支') : t('本地分支'), matches };
  });
  return groups.filter(group => group.matches.length)
    .sort((a, b) => a.matches[0].rank - b.matches[0].rank);
}

export async function openProjectBranches(
  id: number, projectName: string, switched: (head: GitHead | null) => void, refreshHeads: () => Promise<void>,
) {
  if (document.querySelector('.project-git-dialog')) return;
  const previousFocus = document.activeElement;
  const dialog = document.createElement('dialog');
  dialog.className = 'entry-dialog project-git-dialog project-branch-dialog';
  dialog.setAttribute('aria-labelledby', 'project-git-title');
  dialog.innerHTML = `<header class="entry-dialog-header"><strong id="project-git-title">${svgIcon('branch')}${h('切换 Git 分支')}</strong><button type="button" class="icon-button" title="${h('关闭')}" aria-label="${h('关闭')}">${svgIcon('close')}</button></header>
    <form class="entry-form">
      <div class="branch-context"><p class="project-git-context"></p>
        <button type="button" class="branch-fetch" disabled>${svgIcon('refresh')}${h('获取远程更新')}</button>
      </div>
      <p class="project-git-status loading-state" role="status">${h('正在读取分支…')}</p>
      <div class="branch-picker" hidden>
        <div class="search-field">${svgIcon('search')}<input type="search" role="combobox" aria-label="${h('搜索分支')}" placeholder="${h('搜索分支，空格分隔关键词')}" autocomplete="off" spellcheck="false" aria-expanded="true" aria-autocomplete="list" aria-controls="branch-options"></div>
        <div class="branch-results">
          <div role="listbox" id="branch-options" aria-label="${h('目标分支')}"></div>
          <p role="status" hidden>${h('没有匹配的分支')}</p>
        </div>
      </div>
      <p class="form-error project-git-error" role="alert" hidden></p>
      <div class="form-actions">
        <small class="branch-keys" hidden>${h('↑ ↓ 选择，回车切换')}</small>
        <div class="entry-save-actions"><button type="button" class="text-button">${h('取消')}</button><button type="submit" class="primary small" disabled>${h('切换分支')}</button></div>
      </div>
    </form>`;
  const form = dialog.querySelector('form')!;
  const context = dialog.querySelector<HTMLElement>('.project-git-context')!;
  const status = dialog.querySelector<HTMLElement>('.project-git-status')!;
  const errorMessage = dialog.querySelector<HTMLElement>('.project-git-error')!;
  const picker = dialog.querySelector<HTMLElement>('.branch-picker')!;
  const search = picker.querySelector('input')!;
  const list = picker.querySelector<HTMLElement>('[role="listbox"]')!;
  const empty = picker.querySelector('p')!;
  const submit = dialog.querySelector<HTMLButtonElement>('[type="submit"]')!;
  const fetchButton = dialog.querySelector<HTMLButtonElement>('.branch-fetch')!;
  const dismiss = Array.from(dialog.querySelectorAll<HTMLButtonElement>('[type="button"]:not(.branch-fetch)'));
  let switching = false;
  let visible: GitBranch[] = [];
  let active = -1;
  context.textContent = projectName;
  const showError = (message: string, error: unknown) => {
    errorMessage.textContent = t(message, [gitError(error)]);
    errorMessage.hidden = false;
  };

  dismiss.forEach(button => button.addEventListener('click', () => dialog.close()));
  dialog.addEventListener('cancel', event => { if (switching) event.preventDefault(); });
  dialog.addEventListener('close', () => {
    dialog.remove();
    if (previousFocus instanceof HTMLElement && previousFocus.isConnected) previousFocus.focus({ preventScroll: true });
  });
  form.addEventListener('submit', async event => {
    event.preventDefault();
    const target = visible[active];
    if (switching || !target) return;
    switching = fetchButton.disabled = search.disabled = submit.disabled = true;
    list.setAttribute('aria-disabled', 'true');
    dismiss.forEach(button => { button.disabled = true; });
    errorMessage.hidden = true;
    status.classList.add('loading-state');
    status.textContent = t('正在切换分支…');
    status.hidden = false;
    let head: GitHead | null;
    try {
      head = await invoke<GitHead | null>('switch_project_branch', { id, reference: target.reference });
    } catch (error) {
      status.classList.remove('loading-state');
      showError('切换分支失败：{0}', error);
      status.hidden = true;
      switching = fetchButton.disabled = search.disabled = submit.disabled = false;
      list.removeAttribute('aria-disabled');
      dismiss.forEach(button => { button.disabled = false; });
      search.focus();
      void refreshHeads();
      return;
    }
    dialog.close();
    switched(head);
  });

  document.body.append(dialog);
  dialog.showModal();
  try {
    let choices: GitBranch[] = [];
    let current: string | null = null;
    let locals = new Set<string>();
    const load = async () => {
      const { head, branches } = await invoke<GitBranchList>('project_git_branches', { id });
      if (!dialog.open) return;
      current = head.detached ? null : head.name;
      context.textContent = t('{0} · 当前分支：{1}', [projectName, gitHeadLabel(head)]);
      choices = branches;
      locals = new Set(branches.filter(branch => !branch.remote).map(branch => branch.name));
      picker.hidden = !choices.length;
      form.querySelector<HTMLElement>('.branch-keys')!.hidden = picker.hidden;
      picker.style.setProperty('--branch-rows', String(Math.min(8, choices.length)));
      filter();
      if (!picker.hidden) search.focus();
    };
    const select = (index: number) => {
      document.getElementById(`branch-option-${active}`)?.setAttribute('aria-selected', 'false');
      active = index;
      const row = document.getElementById(`branch-option-${index}`);
      submit.disabled = !row;
      errorMessage.hidden = true;
      if (row) {
        row.setAttribute('aria-selected', 'true');
        search.setAttribute('aria-activedescendant', row.id);
        row.scrollIntoView({ block: 'nearest' });
      } else search.removeAttribute('aria-activedescendant');
    };
    const filter = () => {
      const query = search.value.trim();
      visible = [];
      const groups = branchGroups(choices, query);
      let firstDisabled = false;
      list.innerHTML = groups.map(({ remote, label, matches }) => {
        const rows = matches.map(({ branch }) => {
          const note = branch.remote
            ? locals.has(branch.name.slice(branch.name.indexOf('/') + 1)) ? h('已有同名本地分支') : ''
            : branch.name === current ? h('当前分支') : '';
          if (note) {
            if (!visible.length) firstDisabled = true;
            return `<div role="option" aria-disabled="true"><bdi>${escapeHtml(branch.name)}</bdi><small>${note}</small></div>`;
          }
          const index = visible.push(branch) - 1;
          return `<div id="branch-option-${index}" role="option" data-index="${index}" aria-selected="false"><bdi>${escapeHtml(branch.name)}</bdi></div>`;
        });
        return `<div role="group" data-source="${remote ? 'remote' : 'local'}" aria-label="${escapeHtml(label)}">
          <div class="branch-group-title" aria-hidden="true">${svgIcon(remote ? 'globe' : 'computer')}${escapeHtml(label)}<span>${matches.length}</span></div>
          ${rows.join('')}
        </div>`;
      }).join('');
      list.scrollTop = 0;
      empty.hidden = groups.length > 0;
      select(query && visible.length && !firstDisabled ? 0 : -1);
    };
    search.addEventListener('input', filter);
    search.addEventListener('keydown', event => {
      if (event.isComposing || switching) return;
      if (event.key === 'Escape' && search.value) {
        event.preventDefault();
        search.value = '';
        filter();
      }
      if (!visible.length || !['ArrowDown', 'ArrowUp'].includes(event.key)) return;
      event.preventDefault();
      const last = visible.length - 1;
      if (event.key === 'ArrowDown') select(active === last ? 0 : active + 1);
      else select(active <= 0 ? last : active - 1);
    });
    list.addEventListener('click', event => {
      const row = (event.target as HTMLElement).closest<HTMLElement>('[role="option"]');
      if (!row || row.dataset.index === undefined || switching) return;
      select(Number(row.dataset.index));
      search.focus({ preventScroll: true });
    });
    const showStatus = () => {
      status.classList.remove('loading-state');
      status.hidden = choices.length > 0;
      if (!choices.length) status.textContent = t('没有其他可切换的分支');
    };
    fetchButton.addEventListener('click', async () => {
      if (switching) return;
      switching = search.disabled = fetchButton.disabled = submit.disabled = true;
      errorMessage.hidden = true;
      status.hidden = false;
      status.classList.add('loading-state');
      status.textContent = t('正在获取远程更新…');
      fetchButton.setAttribute('aria-busy', 'true');
      try {
        status.textContent = await fetchUpdates(id);
        try { await load(); }
        catch (error) { showError('读取分支失败：{0}', error); }
        void refreshHeads();
      } catch (error) {
        status.hidden = true;
        showError('获取远程更新失败：{0}', error);
      } finally {
        switching = search.disabled = fetchButton.disabled = false;
        fetchButton.removeAttribute('aria-busy');
        submit.disabled = active < 0;
        status.classList.remove('loading-state');
        if (dialog.open && !picker.hidden) search.focus();
      }
    });
    await load();
    fetchButton.disabled = false;
    showStatus();
  } catch (error) {
    status.hidden = true;
    showError('读取分支失败：{0}', error);
  }
}
