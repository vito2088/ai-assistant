import { invoke } from '@tauri-apps/api/core';
import { h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';

export type GitHead = { name: string; detached: boolean };
type GitBranch = { name: string; reference: string; remote: boolean };
type GitBranchList = { head: GitHead; branches: GitBranch[] };

export const gitHeadLabel = (head: GitHead) => head.detached ? t('分离 HEAD · {0}', [head.name]) : head.name;
const gitError = (error: unknown) => t(error instanceof Error ? error.message : String(error));

export async function openProjectBranches(
  id: number, projectName: string, switched: (head: GitHead | null) => void, refreshHeads: () => Promise<void>,
) {
  if (document.querySelector('.project-git-dialog')) return;
  const previousFocus = document.activeElement;
  const dialog = document.createElement('dialog');
  dialog.className = 'entry-dialog project-git-dialog';
  dialog.setAttribute('aria-labelledby', 'project-git-title');
  dialog.innerHTML = `<header class="entry-dialog-header"><strong id="project-git-title">${h('切换 Git 分支')}</strong><button type="button" class="icon-button" title="${h('关闭')}" aria-label="${h('关闭')}">${svgIcon('close')}</button></header>
    <form class="entry-form">
      <p class="project-git-context"></p>
      <p class="project-git-status" role="status">${h('正在读取分支…')}</p>
      <label hidden>${h('目标分支')}<select required></select></label>
      <p class="form-error project-git-error" role="alert" hidden></p>
      <div class="form-actions"><div class="entry-save-actions"><button type="button" class="text-button">${h('取消')}</button><button type="submit" class="primary small" disabled>${h('切换分支')}</button></div></div>
    </form>`;
  const form = dialog.querySelector('form')!;
  const context = dialog.querySelector<HTMLElement>('.project-git-context')!;
  const status = dialog.querySelector<HTMLElement>('.project-git-status')!;
  const errorMessage = dialog.querySelector<HTMLElement>('.project-git-error')!;
  const select = dialog.querySelector('select')!;
  const submit = dialog.querySelector<HTMLButtonElement>('[type="submit"]')!;
  const dismiss = Array.from(dialog.querySelectorAll<HTMLButtonElement>('[type="button"]'));
  let switching = false;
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
    if (switching || !select.value) return;
    switching = select.disabled = submit.disabled = true;
    dismiss.forEach(button => { button.disabled = true; });
    errorMessage.hidden = true;
    status.textContent = t('正在切换分支…');
    status.hidden = false;
    let head: GitHead | null;
    try {
      head = await invoke<GitHead | null>('switch_project_branch', { id, reference: select.value });
    } catch (error) {
      showError('切换分支失败：{0}', error);
      status.hidden = true;
      switching = select.disabled = submit.disabled = false;
      dismiss.forEach(button => { button.disabled = false; });
      select.focus();
      void refreshHeads();
      return;
    }
    dialog.close();
    switched(head);
  });

  document.body.append(dialog);
  dialog.showModal();
  try {
    const { head, branches } = await invoke<GitBranchList>('project_git_branches', { id });
    if (!dialog.open) return;
    context.textContent = t('{0} · 当前分支：{1}', [projectName, gitHeadLabel(head)]);
    const choices = branches.filter(branch => branch.remote || head.detached || branch.name !== head.name);
    if (!choices.length) {
      status.textContent = t('没有其他可切换的分支');
      return;
    }
    select.append(new Option(t('选择分支'), '', true, true));
    for (const remote of [false, true]) {
      const group = document.createElement('optgroup');
      group.label = remote ? t('远程跟踪分支') : t('本地分支');
      for (const branch of choices.filter(branch => branch.remote === remote)) {
        group.append(new Option(branch.name, branch.reference));
      }
      if (group.childElementCount) select.append(group);
    }
    select.addEventListener('change', () => { submit.disabled = !select.value; errorMessage.hidden = true; });
    select.closest('label')!.hidden = false;
    status.hidden = true;
    select.focus();
  } catch (error) {
    status.hidden = true;
    showError('读取分支失败：{0}', error);
  }
}
