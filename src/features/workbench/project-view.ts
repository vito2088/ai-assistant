import { escapeHtml as esc, h, t as tr } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import { projectOpenActions } from './project-open-actions';
import { gitHeadLabel, type GitHead } from './project-git';

export type Platform = 'windows' | 'macos' | 'linux';
export type Computer = { id: string; name: string; platform: Platform; isCurrent: boolean };
export type ComputerDraft = { id?: string; name: string; platform: Platform };
export type Project = { id: number; computerId: string; name: string; target: string; editor: string | null; lastOpenedAt: number | null };
export type ProjectDraft = { id?: number; name: string; target: string; editor: string };

type ProjectState = {
  computers: Computer[];
  selectedComputerId: string;
  computerDraft: ComputerDraft | null;
  projects: Project[];
  search: string;
  projectHeads: ReadonlyMap<string, GitHead>;
};

export function projectManagementPage(state: ProjectState) {
  const { computers, selectedComputerId, computerDraft } = state;
  const selected = computers.find(c => c.id === selectedComputerId);
  const platformName = (platform: Platform) => ({ windows: 'Windows', macos: 'macOS', linux: 'Linux' })[platform];
  return `<div class="workbench-page">
    <div class="computer-switcher"><div class="computer-list" aria-label="${h("电脑列表")}">${computers.map(c => `<button class="computer-chip ${c.id === selectedComputerId ? 'selected' : ''}" data-action="select-computer" data-computer-id="${esc(c.id)}" aria-pressed="${c.id === selectedComputerId}" title="${esc(c.name)} · ${platformName(c.platform)}">${svgIcon('computer')}<strong>${esc(c.name)}</strong><span>${c.isCurrent ? tr("本机") : tr("待绑定")}</span></button>`).join('')}</div><button class="computer-add" data-action="new-computer" title="${h("添加电脑")}" aria-label="${h("添加电脑")}">${svgIcon('add')}</button></div>
    ${computerDraft ? `<form id="computer-form" class="computer-form ${computerDraft.id ? 'is-rename' : ''}"><div class="form-title"><strong>${computerDraft.id ? tr("电脑改名") : tr("添加电脑档案")}</strong><button type="button" class="text-button" data-action="cancel-computer">${h("取消")}</button></div>
      <input id="computer-name" aria-label="${h("电脑名称")}" maxlength="80" required placeholder="${h("例如：家用电脑")}" value="${esc(computerDraft.name)}" />
      ${computerDraft.id ? '' : `<select id="computer-platform" aria-label="${h("电脑系统")}"><option value="windows" ${computerDraft.platform === 'windows' ? 'selected' : ''}>Windows</option><option value="macos" ${computerDraft.platform === 'macos' ? 'selected' : ''}>macOS</option><option value="linux" ${computerDraft.platform === 'linux' ? 'selected' : ''}>Linux</option></select>`}
      <button type="submit" class="primary small">${computerDraft.id ? tr("保存名称") : tr("添加")}</button></form>` : ''}
    ${selected ? `<div class="computer-toolbar"><span>${platformName(selected.platform)} · ${selected.isCurrent ? tr("当前电脑") : tr("待绑定到另一台电脑")}</span><div><button data-action="rename-computer" title="${h("重命名")}">${h("改名")}</button>${selected.isCurrent ? '' : `<button data-action="delete-computer" title="${h("删除电脑档案")}">${h("删除")}</button>`}</div></div>
    ${selected.isCurrent ? projectList(state) : `<section class="remote-computer"><strong>${h("这台电脑尚未绑定")}</strong><p>${h("绑定“{0}”后，可在该电脑上管理项目。", [selected.name])}</p></section>`}` : `<div class="empty"><strong>${h("还没有电脑档案")}</strong></div>`}
  </div>`;
}

function projectList({ projects, search, selectedComputerId, projectHeads }: ProjectState) {
  const query = search.trim().toLowerCase();
  const items = projects.filter(item => item.computerId === selectedComputerId && `${item.name} ${item.target}`.toLowerCase().includes(query));
  return `<section class="page-body workbench-entries" aria-label="${h('项目管理')}">
    <div class="project-list-toolbar">
      <label class="search-field">${svgIcon('search')}<input class="search" id="entry-search" type="search" aria-label="${h('搜索项目名称或路径')}" placeholder="${h('搜索项目名称或路径')}" value="${esc(search)}" /></label>
      <button type="button" class="primary small" data-action="new-entry">${svgIcon('add')}${h('添加项目')}</button>
    </div>
    <div class="list scroll-area">${items.length ? items.map(item => `<div class="entry-item"><div class="entry-row">
      <div class="entry-icon">${svgIcon('folder')}</div>
      <div class="entry-meta"><div class="entry-name"><strong title="${esc(item.name)}">${esc(item.name)}</strong>${projectBranchButton(item, projectHeads.get(item.target))}</div><span title="${esc(item.target)}">${esc(item.target)}</span></div>
      <button class="row-menu" data-action="refresh-project-status" title="${h('刷新状态')}" aria-label="${h('刷新 {0} 的状态', [item.name])}">${svgIcon('refresh')}</button>
      ${projectOpenActions(item)}
      <button class="row-menu" data-action="entry-menu" data-id="${item.id}" title="${h("更多操作")}" aria-label="${h("{0}的更多操作", [item.name])}" aria-haspopup="true" aria-expanded="false">${svgIcon('more')}</button>
    </div></div>`).join('') : `<div class="empty"><div class="empty-icon">${svgIcon('folder')}</div><strong>${query ? h("没有找到匹配项") : h("还没有{0}", [tr('项目')])}</strong><span>${query ? h("试试其他项目名称或路径") : h("点击上方“添加{0}”", [tr('项目')])}</span></div>`}</div>
  </section>`;
}

function projectBranchButton(item: Project, head?: GitHead) {
  if (!head) return '';
  const label = gitHeadLabel(head);
  const title = h('切换分支（当前：{0}）', [label]);
  return `<button type="button" class="project-branch" data-action="project-git-branches" data-id="${item.id}" title="${title}" aria-label="${title}" aria-haspopup="dialog">${svgIcon('branch')}<span>${esc(label)}</span><svg viewBox="0 0 12 12" fill="none" stroke="currentColor" aria-hidden="true"><path d="m3 4.5 3 3 3-3"/></svg></button>`;
}

export function projectForm(draft: ProjectDraft) {
  return `<form id="entry-form" class="entry-form">
    <label>${h("名称")}<input id="draft-name" value="${esc(draft.name)}" maxlength="100" required autofocus placeholder="${h("输入显示名称")}" /></label>
    <label>${h("项目文件夹")}<div class="path-field"><input id="draft-target" value="${esc(draft.target)}" required placeholder="${h("选择项目文件夹")}" /><button type="button" data-action="pick-target">${h("浏览")}</button></div></label>
    <label>${h("外部编辑器（选填）")}<div class="path-field"><input id="draft-editor" value="${esc(draft.editor)}" placeholder="${h("选择外部编辑器的程序路径")}" /><button type="button" data-action="pick-editor">${h("浏览")}</button></div></label>
    <p class="form-error entry-error" role="alert" hidden></p>
    <div class="form-actions">${draft.id ? `<button type="button" class="danger-link" data-action="delete-entry">${h("移除项目")}</button>` : '<span></span>'}<div class="entry-save-actions"><button type="button" class="text-button" data-action="cancel-entry">${h("取消")}</button><button type="submit" class="primary small">${h("保存")}</button></div></div>
  </form>`;
}
