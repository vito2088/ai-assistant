import { escapeHtml as esc, h, t as tr } from '../../shared/i18n';
import { svgIcon, robotMark } from '../../shared/icons';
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
  favorites?: number[];
  reverse?: boolean;
  terminal?: boolean;
  projectHeads: ReadonlyMap<string, GitHead>;
};

export function projectManagementPage(state: ProjectState) {
  const { computers, selectedComputerId, computerDraft } = state;
  const selected = computers.find(c => c.id === selectedComputerId);
  return `<div class="workbench-page scroll-area">
    ${computerDraft ? `<form id="computer-form" class="computer-form ${computerDraft.id ? 'is-rename' : ''}"><div class="form-title"><strong>${computerDraft.id ? tr("电脑改名") : tr("添加电脑档案")}</strong><button type="button" class="text-button" data-action="cancel-computer">${h("取消")}</button></div>
      <input id="computer-name" aria-label="${h("电脑名称")}" maxlength="80" required placeholder="${h("例如：家用电脑")}" value="${esc(computerDraft.name)}" />
      ${computerDraft.id ? '' : `<select id="computer-platform" aria-label="${h("电脑系统")}"><option value="windows" ${computerDraft.platform === 'windows' ? 'selected' : ''}>Windows</option><option value="macos" ${computerDraft.platform === 'macos' ? 'selected' : ''}>macOS</option><option value="linux" ${computerDraft.platform === 'linux' ? 'selected' : ''}>Linux</option></select>`}
      <button type="submit" class="primary small">${computerDraft.id ? tr("保存名称") : tr("添加")}</button></form>` : ''}
    ${selected ? `<div class="project-title"><h1>${h("项目管理")}</h1>
      ${selected.isCurrent ? `<button class="primary small" data-action="new-entry">${svgIcon('add')}${h("添加项目")}</button>` : `<button class="text-button" data-action="delete-computer">${h("删除电脑档案")}</button>`}
    </div>
    ${selected.isCurrent ? projectList(state) : `<section class="remote-computer"><strong>${h("这台电脑尚未绑定")}</strong><p>${h("绑定“{0}”后，可在该电脑上管理项目。", [selected.name])}</p></section>`}` : `<div class="empty"><strong>${h("还没有电脑档案")}</strong></div>`}
  </div>`;
}

export function favoriteProjects(projects: Project[], favorites?: number[]) {
  if (!favorites) return projects.slice(0, 3);
  return favorites.flatMap(id => projects.find(p => p.id === id) ?? []).slice(0, 3);
}

function openedAt(time: number | null) {
  if (!time) return '—';
  const minutes = Math.max(0, Math.floor((Date.now() - time) / 60000));
  if (minutes === 0) return tr('刚刚');
  if (minutes < 60) return tr('{0} 分钟前', [minutes]);
  if (minutes < 1440) return tr('{0} 小时前', [Math.floor(minutes / 60)]);
  return new Date(time).toLocaleDateString(undefined, { month:'numeric', day:'numeric' });
}

function menu(item: Project) {
  return `<button class="row-menu" data-action="entry-menu" data-id="${item.id}" title="${h('更多操作')}" aria-label="${h('{0}的更多操作', [item.name])}" aria-haspopup="true" aria-expanded="false">${svgIcon('more')}</button>`;
}

function projectCard(item: Project, index: number, head?: GitHead) {
  const glyph = (['code','sparkle','layers'] as const)[index];
  return `<article class="favorite-card shade-${index}">
    <svg class="card-waves" viewBox="0 0 260 90" preserveAspectRatio="none" aria-hidden="true">
      <path d="M35 90Q125 75 167 46T280 27V97Z" opacity=".13"/><path d="M56 95Q115 67 187 65T283 10V98Z" opacity=".17"/>
      <path d="M119 98Q158 74 210 65T276 39V97Z" opacity=".19"/><path d="M85 93Q140 75 172 52T276 28" stroke="white" opacity=".9" fill="none"/>
    </svg>
    <div class="favorite-heading"><button data-action="open-project-editor" data-id="${item.id}" title="${esc(item.target)}">
      <span class="favorite-folder">${svgIcon(glyph)}</span><strong>${esc(item.name)}</strong></button>${menu(item)}</div>
    <div class="favorite-info">${projectBranchButton(item,head)}<time>${esc(openedAt(item.lastOpenedAt))}</time></div>
  </article>`;
}

function projectGlyph(item: Project) {
  const target = item.target.toLowerCase().replaceAll('\\', '/');
  if (target.endsWith('/my-assistant')) return robotMark();
  if (target.includes('/react/')) return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" aria-hidden="true"><g stroke-width="1.35"><ellipse cx="12" cy="12" rx="11" ry="4.3"/><ellipse cx="12" cy="12" rx="11" ry="4.3" transform="rotate(60 12 12)"/><ellipse cx="12" cy="12" rx="11" ry="4.3" transform="rotate(120 12 12)"/><circle cx="12" cy="12" r="1" fill="currentColor"/></g></svg>';
  if (target.includes('/vue/')) return '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M1 4h5l6 10 6-10h5L12 23Z" fill="currentColor" stroke="none"/><path d="M6 4h4l2 3.5L14 4h4l-6 10Z" fill="#33465b" stroke="none"/></svg>';
  return svgIcon('project');
}

function projectList({ projects, search, selectedComputerId, projectHeads, favorites, reverse, terminal }: ProjectState) {
  const query = search.trim().toLowerCase();
  const local = projects.filter(item => item.computerId === selectedComputerId);
  const items = local.filter(item => `${item.name} ${item.target}`.toLowerCase().includes(query));
  if (reverse) items.reverse();
  const pinned = favoriteProjects(local, favorites);
  return `<section class="workbench-entries" aria-label="${h('项目管理')}">
    ${!query && local.length ? `<div class="favorites-title">${svgIcon('star')}<h2>${h('常用项目')}</h2>
      <button data-action="manage-favorites">${svgIcon('sliders')}${h('管理')}</button></div>
      <div class="favorites">${pinned.map((item,i) => projectCard(item,i,projectHeads.get(item.target))).join('')}</div>` : ''}
    <div class="project-list-toolbar">
      <h2>${h('全部项目')}</h2><span>${items.length}</span>
      <label class="search-field">${svgIcon('search')}<input class="search" id="entry-search" type="search" aria-label="${h('搜索项目名称或路径')}" placeholder="${h('搜索项目名称或路径')}" value="${esc(search)}" /></label>
      <button class="row-menu" data-action="refresh-project-status" title="${h('刷新状态')}" aria-label="${h('刷新状态')}">${svgIcon('refresh')}</button>
    </div>
    ${items.length ? `<div class="project-table"><div class="project-grid project-head"><span>${h('项目名称')}</span><span>${h('当前分支')}</span>
      <button data-action="project-sort">${svgIcon(reverse?'arrow-up':'arrow-down')}${h('最近打开')}</button><span>${h('快捷操作')}</span></div>
      ${items.map((item,i) => `<div class="project-grid project-line">
        <button class="project-link" data-action="open-project-editor" data-id="${item.id}" title="${esc(item.target)}">
          <span class="project-symbol shade-${i%5}">${projectGlyph(item)}</span>
          <span><strong>${esc(item.name)}</strong><small>${esc(item.target)}</small></span>
        </button>
        ${projectBranchButton(item,projectHeads.get(item.target)) || '<span>—</span>'}
        <time>${esc(openedAt(item.lastOpenedAt))}</time>
        <div class="project-shortcuts">${projectOpenActions(item,terminal)}${menu(item)}</div>
      </div>`).join('')}</div>`
      : `<div class="empty"><div class="empty-icon">${svgIcon('folder')}</div><strong>${query ? h('没有找到匹配项') : h('还没有{0}', [tr('项目')])}</strong><span>${query ? h('试试其他项目名称或路径') : h('点击上方“添加{0}”', [tr('项目')])}</span></div>`}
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
