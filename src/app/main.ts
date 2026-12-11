import { t as tr, h, languages, getLocale, setLocale, escapeHtml as esc } from '../shared/i18n';
import { invoke } from '@tauri-apps/api/core';
import { getVersion } from '@tauri-apps/api/app';
import { currentMonitor, primaryMonitor, getCurrentWindow, LogicalSize, PhysicalPosition } from '@tauri-apps/api/window';
import { listen } from '@tauri-apps/api/event';
import { open, save } from '@tauri-apps/plugin-dialog';
import { confirm as confirmDialog, keepConfirmationOnTop } from '../shared/app-dialog';
import { disable, enable, isEnabled } from '@tauri-apps/plugin-autostart';
import './sidebar.css';
import { Tools } from '../features/tools/tools';
import { Ai } from '../features/ai/ai';
import { TerminalWorkspace } from '../features/terminal/terminal';
import { FileManager } from '../features/file-manager/file-manager';
import { BrowserWorkspace } from '../features/browser/browser';
import { EditorPage } from '../features/code-editor/editor-page';
import type { Project as EditorProject } from '../features/code-editor/editor-api';
import { projectOpenActions } from '../features/workbench/project-open-actions';
import { openSettingsEditor, type SettingsDocument } from '../features/settings/settings-editor';
import { parseFeatureOrder, orderedGroups, moveFeature, type FeatureOrder } from '../features/settings/feature-order';
import { featureGroups, parseVisibility, groupState, isFeatureAvailable, setFeatureVisible } from '../features/settings/feature-visibility';
import { parseTodoGrouping, type TodoGrouping } from '../features/documents/todo-timeline';
import { parseTodoDateDisplay, todoDateOptions, todoDatePrefix, todoForm, todoPage, compactTodoRows, type Todo, type TodoDateDisplay } from '../features/documents/todo-view';
import { openTodoEditor } from '../features/documents/todo-editor';
import { filterTodosByTag, openTodoTagEditor, readTodoTags, todoTagFilter, updateTodoTagSummary, type TodoTag, type TodoTagFilter } from '../features/documents/todo-tags';
import { openTodoImages, pastedImages, prepareTodoImages, releaseTodoImages, todoImagePayload, type TodoImageDraft } from '../features/documents/todo-images';
import { notesPage, type NoteItem } from '../features/documents/notes-view';
import { svgIcon } from '../shared/icons';
import { AboutSettings } from '../features/settings/about';
import { gitHeadLabel, openProjectBranches, type GitHead } from '../features/workbench/project-git';
import { openProjectGitStatus } from '../features/workbench/project-git-status';

type Mode = 'expanded' | 'icon' | 'compact';
type Page = 'document' | 'workbench' | 'terminal' | 'files' | 'browser' | 'editor' | 'tools' | 'ai' | 'settings';
type DocumentSection = 'todo' | 'note';
type Kind = 'project' | 'app';
type Platform = 'windows' | 'macos' | 'linux';
type SettingsSection = 'general' | 'features' | 'screenshot' | 'recording' | 'shortcuts' | 'ai' | 'terminal' | 'advanced' | 'about';
const settingsSections: { id: SettingsSection; label: string }[] = [
  { id: 'general', label: '常规设置' }, { id: 'features', label: '功能显示' },
  { id: 'screenshot', label: '截图设置' }, { id: 'recording', label: '录屏设置' },
  { id: 'shortcuts', label: '快捷键' }, { id: 'ai', label: 'AI 模型' },
  { id: 'terminal', label: '终端设置' },
  { id: 'advanced', label: '高级设置' }, { id: 'about', label: '关于' },
];
let settingsSection: SettingsSection = 'general';
try {
  const saved = localStorage.getItem('settings_section');
  if (settingsSections.some(section => section.id === saved)) settingsSection = saved as SettingsSection;
} catch { /* Default to general settings. */ }
type Computer = { id: string; name: string; platform: Platform; isCurrent: boolean };
type Launcher = { id: number; computerId: string; kind: Kind; name: string; target: string; editor: string | null; lastOpenedAt: number | null };
type Draft = { id?: number; kind: Kind; name: string; target: string; editor: string };
type ComputerDraft = { id?: string; name: string; platform: Platform };

const windowRef = getCurrentWindow();
const app = document.querySelector<HTMLDivElement>('#app')!;
const appView = document.createElement('div');
appView.className = 'app-view';
app.append(appView);
let visibility = parseVisibility(null);
let featureOrder = parseFeatureOrder(null);
let savingFeatureOrder = false;
const orderedFeatures = () => orderedGroups(featureOrder).map(group => ({
  ...group, children: group.children.filter(child => isFeatureAvailable(child.id)),
}));
const orderedPages = (): Page[] => [...orderedFeatures().filter(group=>groupState(visibility,group.id).visible).map(group=>group.id), 'settings'];
let savingVisibility = false;
let mode: Mode = 'expanded';
let page: Page = 'document';
let documentSection: DocumentSection = 'todo';
let workbenchSection: Kind = 'project';
let computers: Computer[] = [];
let selectedComputerId = '';
let computerDraft: ComputerDraft | null = null;
let pinned = false;
let autostart = false;
let appVersion = '';
let todos: Todo[] = [];
let todoRevision = 0;
let todoTags: TodoTag[] = [];
let todoTagsRevision = 0;
let activeTodoTag: TodoTagFilter = 'all';
let todoDateDisplay: TodoDateDisplay = 'none';
let todoGrouping: TodoGrouping = 'none';
let windowFullscreen = false;
let changingWindowFullscreen: Promise<void> | undefined;
let savingTodoDisplay = false;
let notes: NoteItem[] = [];
let noteRevision = 0;
let projects: Launcher[] = [];
let projectHeads = new Map<string, GitHead>();
let projectHeadsRequest = 0;
let apps: Launcher[] = [];
let draggedTodo: number | null = null;
let movingTodo = false;
let todoDraft = '';
let todoError = '';
let savingTodo = false;
let todoImages: TodoImageDraft[] = [];
let pastingTodoImages = false;
let draftTagIds: number[] = [];
const todoComposer = () => ({ todoDraft, todoError, savingTodo, todoImages, pastingTodoImages, todoTags, draftTagIds });
let compactTodoOpen = false;
let noteDraft = '';
let noteError = '';
let editingNoteId: number | null = null;
let savingNote = false;
let savingEntry = false;
let savingComputer = false;
let updatingAutostart = false;
let savingLanguage = false;
let settingsFile: SettingsDocument | null = null;
let settingsRevision = '';
let reloadingSettings = false;
let resettingSettings = false;
let transferringDatabase = false;
let applyingMode = false;
let resizeTimer: number | undefined;
const defaultExpandedSize = [1080, 740] as const;
let expandedSize: number[] = [...defaultExpandedSize];
try {
  const saved = JSON.parse(localStorage.getItem('expanded_window_size') ?? 'null');
  if (Array.isArray(saved) && saved.length === 2 && saved.every(n => Number.isFinite(n) && n >= 360 && n <= 10000)) {
    const wasDefaultSize = (saved[0] === 800 && saved[1] === 560) || (saved[0] === 880 && saved[1] === 620);
    expandedSize = wasDefaultSize ? [...defaultExpandedSize] : saved;
    if (wasDefaultSize) localStorage.setItem('expanded_window_size', JSON.stringify(expandedSize));
  }
} catch { /* Use the default size if the local preference is unavailable. */ }
let settingsDeferred = false;
let draft: Draft | null = null;
let dialogDraft: Draft | null = null;
let entryError = '';
let pickingEntry = false;
let notice = '';
let noticeTimer: number | undefined;
let positionTimer: number | undefined;
let search = '';
let miniDragStart: { x: number; y: number } | null = null;
let suppressMiniExpand = false;
const tools = new Tools(() => {
  if (mode === 'expanded' && (page === 'tools' || page === 'settings')) render();
  else app.querySelectorAll<HTMLElement>('.tools-recording-dot').forEach(dot => { dot.hidden = !tools.recording; });
}, toast, path => visibility.aiChat ? ai.screenshotView(path) : '');
const about = new AboutSettings(() => {
  if (mode === 'expanded' && page === 'settings' && settingsSection === 'about') render();
});
const ai = new Ai(() => { if (mode === 'expanded') render(); }, toast, () => { page = 'ai'; render(); void saveSetting('page', page); }, () => notes, refresh);
const terminal = new TerminalWorkspace(toast, () => { rememberSettingsSection('terminal'); page = 'settings'; render(); void saveSetting('page',page); }, () => { rememberSettingsSection('ai'); page = 'settings'; render(); void saveSetting('page',page); }, () => { if(mode==='expanded'&&page==='settings'&&settingsSection==='terminal')render(); });
const files = new FileManager(toast);
const browser = new BrowserWorkspace(toast);
const editor = new EditorPage();

const errorText = (error: unknown) => typeof error === 'string' ? error : error instanceof Error ? error.message : String(error);
const setting = (key: string) => invoke<string | null>('get_setting', { key });
const saveSetting = (key: string, value: string) => invoke('set_setting', { key, value });

function toast(message: string) {
  notice = message;
  clearTimeout(noticeTimer);
  app.querySelector('.toast')?.remove();
  app.insertAdjacentHTML('beforeend', `<div class="toast" role="status">${esc(notice)}</div>`);
  noticeTimer = window.setTimeout(() => { notice = ''; app.querySelector('.toast')?.remove(); }, 3500);
}

async function refreshProjectHeads(reportError = false) {
  if (mode !== 'expanded' || page !== 'workbench' || workbenchSection !== 'project') return;
  const request = ++projectHeadsRequest;
  const localProjects = projects.filter(item => item.computerId === selectedComputerId);
  if (!localProjects.length) return;
  const heads = await invoke<Record<number, GitHead>>('project_git_heads', { ids: localProjects.map(item => item.id) })
    .catch(error => { if (reportError) throw error; return null; });
  if (!heads || request !== projectHeadsRequest) return;
  const next = new Map<string, GitHead>();
  for (const { id, target } of localProjects) {
    if (heads[id]) next.set(target, heads[id]);
  }
  const changed = localProjects.some(({ target }) => {
    const previous = projectHeads.get(target), current = next.get(target);
    return previous?.name !== current?.name || previous?.detached !== current?.detached;
  });
  projectHeads = next;
  if (changed && mode === 'expanded' && page === 'workbench' && workbenchSection === 'project') render();
}

async function refresh() {
  const todoVersion = todoRevision;
  const tagsVersion = todoTagsRevision;
  const noteVersion = noteRevision;
  const [todoResult, noteResult, computersResult, tagsResult] = await Promise.allSettled([
    invoke<Todo[]>('list_todos'),
    invoke<NoteItem[]>('list_notes'),
    invoke<Computer[]>('list_computers'),
    invoke<TodoTag[]>('list_todo_tags'),
  ]);
  if (todoResult.status === 'fulfilled' && todoVersion === todoRevision) todos = todoResult.value;
  if (tagsResult.status === 'fulfilled' && tagsVersion === todoTagsRevision) {
    todoTags = tagsResult.value;
    draftTagIds = draftTagIds.filter(id => todoTags.some(tag => tag.id === id));
    if (typeof activeTodoTag === 'number' && !todoTags.some(tag => tag.id === activeTodoTag)) activeTodoTag = 'all';
    if (!todoTags.length) activeTodoTag = 'all';
  }
  if (noteResult.status === 'fulfilled' && noteVersion === noteRevision) notes = noteResult.value;
  if (computersResult.status === 'fulfilled') {
    computers = computersResult.value;
    if (!computers.some(c => c.id === selectedComputerId)) selectedComputerId = computers.find(c => c.isCurrent)?.id ?? computers[0]?.id ?? '';
  }
  const [projectResult, appResult] = await Promise.allSettled(selectedComputerId ? [
    invoke<Launcher[]>('list_launchers', { kind: 'project', computerId: selectedComputerId }),
    invoke<Launcher[]>('list_launchers', { kind: 'app', computerId: selectedComputerId }),
  ] : [Promise.resolve([] as Launcher[]), Promise.resolve([] as Launcher[])]);
  if (projectResult.status === 'fulfilled') projects = projectResult.value;
  if (appResult.status === 'fulfilled') apps = appResult.value;
  render();
  void refreshProjectHeads();
  const failure = [todoResult, noteResult, computersResult, tagsResult, projectResult, appResult].find(result => result.status === 'rejected');
  if (failure?.status === 'rejected') throw failure.reason;
}

async function applyMode(next: Mode, persist = true) {
  await changingWindowFullscreen?.catch(() => {});
  if (windowFullscreen) await setWindowFullscreen(false);
  if (next === 'compact' && !visibility.todo) next = 'expanded';
  if (next !== 'compact') compactTodoOpen = false;
  mode = next;
  applyingMode = true;
  clearTimeout(resizeTimer);
  const size = next === 'expanded' ? [...expandedSize] : next === 'compact' ? [360, 360] : [184, 184];
  let minWidth = 520, minHeight = 420;
  if (next === 'expanded') {
    const monitor = await currentMonitor().catch(() => null);
    if (monitor) {
      size[0] = Math.min(size[0], Math.max(360, Math.floor(monitor.workArea.size.width / monitor.scaleFactor) - 24));
      size[1] = Math.min(size[1], Math.max(360, Math.floor(monitor.workArea.size.height / monitor.scaleFactor) - 24));
      minWidth = Math.min(minWidth, size[0]);
      minHeight = Math.min(minHeight, size[1]);
    }
  }
  try {
    await windowRef.setResizable(false);
    await windowRef.setMinSize(next === 'expanded' ? new LogicalSize(minWidth, minHeight) : new LogicalSize(70, 70));
    await windowRef.setSize(new LogicalSize(Math.max(next === 'expanded' ? minWidth : 70, size[0]), Math.max(next === 'expanded' ? minHeight : 70, size[1])));
    await windowRef.setResizable(next === 'expanded');
  } finally { applyingMode = false; }
  if (persist) await saveSetting('mode', next);
  render();
  void refreshProjectHeads();
}

async function setWindowFullscreen(fullscreen: boolean) {
  if (changingWindowFullscreen || windowFullscreen === fullscreen) return;
  clearTimeout(resizeTimer);
  clearTimeout(positionTimer);
  changingWindowFullscreen = windowRef.setFullscreen(fullscreen).then(() => { windowFullscreen = fullscreen; });
  try {
    await changingWindowFullscreen;
  } finally {
    changingWindowFullscreen = undefined;
  }
}

async function togglePin() {
  const next = !pinned;
  await windowRef.setAlwaysOnTop(next);
  pinned = next;
  render();
  await saveSetting('pinned', String(next));
  toast(next ? tr("已固定位置并置顶") : tr("已解除固定"));
}

function aiBadge() {
  return visibility.aiChat && ai.hasActiveModel() ? `<span class="brand-ai-badge" title="${h('AI 功能已启用')}" aria-label="${h('AI 功能已启用')}">AI</span>` : '';
}
function topBar() {
  return `<header class="topbar" data-drag>
    <div class="brand"><span class="brand-mark">${svgIcon('sparkle')}${aiBadge()}</span><span>${h("小助手")}</span></div>
    <div class="window-actions">
      <button type="button" class="icon-button ${windowFullscreen ? 'active' : ''}" data-action="window-fullscreen" title="${h(windowFullscreen ? '退出全屏' : '全屏')}" aria-label="${h(windowFullscreen ? '退出全屏' : '全屏')}">${svgIcon(windowFullscreen ? 'exit-fullscreen' : 'fullscreen')}</button>
      <button class="icon-button ${pinned ? 'active' : ''}" data-action="pin" title="${pinned ? tr("解除固定与置顶") : tr("固定位置并置顶")}" aria-label="${pinned ? tr("解除固定与置顶") : tr("固定位置并置顶")}" aria-pressed="${pinned}">${svgIcon('pin')}</button>
      <button class="icon-button" data-action="icon" title="${h("收起为桌面小图标")}" aria-label="${h("收起为桌面小图标")}">${svgIcon('collapse')}</button>
      <button class="icon-button" data-action="minimize" title="${h("最小化")}" aria-label="${h("最小化")}">${svgIcon('minimize')}</button>
      <button class="icon-button" data-action="hide-to-tray" title="${h("收起到系统托盘")}" aria-label="${h("收起到系统托盘")}">${svgIcon('close')}</button>
    </div>
  </header>`;
}

function documentPage() {
  return `<div class="document-page"><nav class="document-tabs" aria-label="${h("待办与速记切换")}">
    ${orderedFeatures().find(group=>group.id==='document')!.children.filter(child=>visibility[child.id]).map(child=>`<button class="document-tab ${documentSection===child.id?'selected':''}" data-action="document-section" data-section="${child.id}" aria-current="${documentSection===child.id?'page':'false'}">${h(child.label)}</button>`).join('')}
  </nav>${documentSection === 'todo'
      ? todoPage(todos, todoComposer(), todoDateDisplay, todoGrouping, savingTodoDisplay || reloadingSettings || resettingSettings, activeTodoTag)
      : notesPage(notes, { noteDraft, noteError, editingNoteId, savingNote }, note => visibility.aiChat ? ai.noteView(note) : '')}</div>`;
}

function workbenchPage() {
  const selected = computers.find(c => c.id === selectedComputerId);
  const platformName = (platform: Platform) => ({ windows: 'Windows', macos: 'macOS', linux: 'Linux' })[platform];
  return `<div class="workbench-page">
    <div class="computer-switcher"><div class="computer-list" aria-label="${h("电脑列表")}">${computers.map(c => `<button class="computer-chip ${c.id === selectedComputerId ? 'selected' : ''}" data-action="select-computer" data-computer-id="${esc(c.id)}" aria-pressed="${c.id === selectedComputerId}" title="${esc(c.name)} · ${platformName(c.platform)}"><strong>${esc(c.name)}</strong><span>${c.isCurrent ? tr("本机") : tr("待绑定")}</span></button>`).join('')}</div><button class="computer-add" data-action="new-computer" title="${h("添加电脑")}" aria-label="${h("添加电脑")}">${svgIcon('add')}</button></div>
    ${computerDraft ? `<form id="computer-form" class="computer-form ${computerDraft.id ? 'is-rename' : ''}"><div class="form-title"><strong>${computerDraft.id ? tr("电脑改名") : tr("添加电脑档案")}</strong><button type="button" class="text-button" data-action="cancel-computer">${h("取消")}</button></div>
      <input id="computer-name" aria-label="${h("电脑名称")}" maxlength="80" required placeholder="${h("例如：家用电脑")}" value="${esc(computerDraft.name)}" />
      ${computerDraft.id ? '' : `<select id="computer-platform" aria-label="${h("电脑系统")}"><option value="windows" ${computerDraft.platform === 'windows' ? 'selected' : ''}>Windows</option><option value="macos" ${computerDraft.platform === 'macos' ? 'selected' : ''}>macOS</option><option value="linux" ${computerDraft.platform === 'linux' ? 'selected' : ''}>Linux</option></select>`}
      <button type="submit" class="primary small">${computerDraft.id ? tr("保存名称") : tr("添加")}</button></form>` : ''}
    ${selected ? `<div class="computer-toolbar"><span>${platformName(selected.platform)} · ${selected.isCurrent ? tr("当前电脑") : tr("待绑定到另一台电脑")}</span><div><button data-action="rename-computer" title="${h("重命名")}">${h("改名")}</button>${selected.isCurrent ? '' : `<button data-action="delete-computer" title="${h("删除电脑档案")}">${h("删除")}</button>`}</div></div>
    <nav class="document-tabs workbench-tabs" aria-label="${h("工作台子栏目")}">${orderedFeatures().find(group=>group.id==='workbench')!.children.filter(child=>visibility[child.id]).map(child=>`<button class="document-tab ${workbenchSection===child.id?'selected':''}" data-action="workbench-section" data-section="${child.id}">${h(child.label)}</button>`).join('')}${selected.isCurrent ? `<button class="workbench-add" data-action="new-entry" data-kind="${workbenchSection}" title="${h("添加{0}", [workbenchSection === 'project' ? tr("项目") : tr("应用")])}" aria-label="${h("添加{0}", [workbenchSection === 'project' ? tr("项目") : tr("应用")])}">${h("添加{0}", [workbenchSection === 'project' ? tr("项目") : tr("应用")])}</button>` : ''}</nav>
    ${selected.isCurrent ? entryPage(workbenchSection) : `<section class="remote-computer"><strong>${h("这台电脑尚未绑定")}</strong><p>${h("项目与应用的路径属于各自的电脑。以后开启同步后，可在“{0}”上绑定此档案并添加入口。", [selected.name])}</p></section>`}` : `<div class="empty"><strong>${h("还没有电脑档案")}</strong></div>`}
  </div>`;
}

function entryPage(kind: Kind) {
  const items = (kind === 'project' ? projects : apps).filter(x => `${x.name} ${x.target}`.toLowerCase().includes(search.toLowerCase()));
  const title = kind === 'project' ? tr("项目") : tr("应用");
  return `<section class="page-body workbench-entries">
    <input class="search" id="entry-search" placeholder="${h("搜索{0}…", [title])}" value="${esc(search)}" />
    <div class="list scroll-area">${items.length ? items.map(item => `<div class="entry-item"><div class="entry-row">
      <div class="entry-icon">${kind === 'project' ? '⌘' : '◈'}</div>
      <div class="entry-meta"><div class="entry-name"><strong title="${esc(item.name)}">${esc(item.name)}</strong>${kind === 'project' ? projectBranchButton(item) : ''}</div><span title="${esc(item.target)}">${esc(item.target)}</span></div>
      ${kind === 'project' ? `<button class="row-menu" data-action="refresh-project-status" title="${h('刷新状态')}" aria-label="${h('刷新 {0} 的状态', [item.name])}">${svgIcon('refresh')}</button>` : ''}
      ${kind === 'project' ? projectOpenActions(item) : `<button class="open-button" type="button" data-action="launch" data-id="${item.id}">${h("打开 ↗")}</button>`}
      <button class="row-menu" data-action="entry-menu" data-id="${item.id}" data-kind="${kind}" title="${h("更多操作")}" aria-label="${h("{0}的更多操作", [item.name])}" aria-haspopup="true" aria-expanded="false">${svgIcon('more')}</button>
    </div></div>`).join('') : `<div class="empty"><div class="empty-icon">${kind === 'project' ? '⌘' : '◈'}</div><strong>${search ? tr("没有找到匹配项") : tr("还没有{0}", [title])}</strong><span>${search ? tr("试试上方的添加按钮") : tr("点击上方“添加{0}”", [title])}</span></div>`}</div>
  </section>`;
}

function projectBranchButton(item: Launcher) {
  const head = projectHeads.get(item.target);
  if (!head) return '';
  const label = gitHeadLabel(head);
  const title = h('切换分支（当前：{0}）', [label]);
  return `<button type="button" class="project-branch" data-action="project-git-branches" data-id="${item.id}" title="${title}" aria-label="${title}" aria-haspopup="dialog">${svgIcon('branch')}<span>${esc(label)}</span><svg viewBox="0 0 12 12" fill="none" stroke="currentColor" aria-hidden="true"><path d="m3 4.5 3 3 3-3"/></svg></button>`;
}

function entryForm() {
  if (!draft) return '';
  return `<form id="entry-form" class="entry-form">
    <label>${h("名称")}<input id="draft-name" value="${esc(draft.name)}" maxlength="100" required autofocus placeholder="${h("输入显示名称")}" /></label>
    <label>${draft.kind === 'project' ? tr("项目文件夹") : tr("应用入口")}<div class="path-field"><input id="draft-target" value="${esc(draft.target)}" required placeholder="${draft.kind === 'project' ? tr("选择项目文件夹") : tr("选择程序文件或应用")}" /><button type="button" data-action="pick-target">${h("浏览")}</button></div></label>
    ${draft.kind === 'project' ? `<label>${h("外部编辑器（选填）")}<div class="path-field"><input id="draft-editor" value="${esc(draft.editor)}" placeholder="${h("选择外部编辑器的程序路径")}" /><button type="button" data-action="pick-editor">${h("浏览")}</button></div></label>` : ''}
    <p class="form-error entry-error" role="alert" hidden></p>
    <div class="form-actions">${draft.id ? `<button type="button" class="danger-link" data-action="delete-entry">${h("移除入口")}</button>` : '<span></span>'}<div class="entry-save-actions"><button type="button" class="text-button" data-action="cancel-entry">${h("取消")}</button><button type="submit" class="primary small">${h("保存")}</button></div></div>
  </form>`;
}

function editWorkspaceEntry(entry: Launcher, focusEditor = false) {
  entryError = '';
  draft = { id: entry.id, kind: entry.kind, name: entry.name, target: entry.target, editor: entry.editor ?? '' };
  render();
  if (focusEditor) app.querySelector<HTMLInputElement>('#draft-editor')?.focus();
}

function syncEntryDialog() {
  let dialog = app.querySelector<HTMLDialogElement>('.entry-dialog');
  if (!draft || mode !== 'expanded' || page !== 'workbench') {
    dialog?.close(); dialog?.remove(); dialogDraft = null;
    return;
  }
  if (!dialog || dialogDraft !== draft) {
    dialog?.close(); dialog?.remove();
    dialog = document.createElement('dialog');
    dialog.className = 'entry-dialog';
    dialog.setAttribute('aria-labelledby', 'entry-dialog-title');
    dialog.innerHTML = `<header class="entry-dialog-header"><strong id="entry-dialog-title">${h(draft.id ? '编辑{0}' : '添加{0}', [draft.kind === 'project' ? tr('项目') : tr('应用')])}</strong><button type="button" class="icon-button" data-action="cancel-entry" title="${h('关闭')}" aria-label="${h('关闭')}">${svgIcon('close')}</button></header>${entryForm()}`;
    app.append(dialog);
    dialogDraft = draft;
    dialog.showModal();
  }
  for (const [field, value] of [['name', draft.name], ['target', draft.target], ['editor', draft.editor]]) {
    const input = dialog.querySelector<HTMLInputElement>(`#draft-${field}`);
    if (input && input.value !== value) input.value = value;
  }
  dialog.querySelectorAll<HTMLInputElement | HTMLButtonElement>('input,button').forEach(control => { control.disabled = savingEntry || pickingEntry; });
  dialog.querySelector<HTMLButtonElement>('button[type=submit]')!.textContent = savingEntry ? tr('保存中…') : tr('保存');
  const error = dialog.querySelector<HTMLElement>('.entry-error')!;
  error.textContent = entryError;
  error.hidden = !entryError;
}

function closeEntryDialog() {
  if (savingEntry || pickingEntry) return;
  const kind = draft?.kind;
  draft = null; entryError = ''; render();
  if (kind) app.querySelector<HTMLButtonElement>(`[data-action="new-entry"][data-kind="${kind}"]`)?.focus();
}

function featureSettings() {
  const handle = (id: string, label: string) => `<button type="button" class="feature-drag-handle" draggable="${!savingFeatureOrder}" data-order-handle="${id}" title="${h('按住拖动排序，或按 Alt 加上下方向键')}" aria-label="${h('调整顺序')} ${h(label)}">⠿</button>`;
  return `<div class="settings-card feature-settings"><div><strong id="feature-settings-title">${h('功能显示')}</strong><p>${h('勾选显示，按住左侧手柄拖动排序；自动保存。')}</p></div>
    <ul class="feature-tree" aria-labelledby="feature-settings-title" aria-busy="${savingFeatureOrder}">${orderedFeatures().map(group => {
      const state = groupState(visibility, group.id);
      return `<li data-order-id="${group.id}" data-order-parent="root"><div class="feature-order-row">${handle(group.id, group.label)}<label class="feature-parent"><input type="checkbox" data-feature="${group.id}" ${state.checked?'checked':''} ${savingVisibility || savingFeatureOrder?'disabled':''}><span>${h(group.label)}</span><small>${group.children.filter(child=>visibility[child.id]).length}/${group.children.length}</small></label></div>
        <ul>${group.children.map(child=>`<li data-order-id="${child.id}" data-order-parent="${group.id}"><div class="feature-order-row">${handle(child.id, child.label)}<label><input type="checkbox" data-feature="${child.id}" ${visibility[child.id]?'checked':''} ${savingVisibility || savingFeatureOrder?'disabled':''}><span>${h(child.label)}</span></label></div></li>`).join('')}</ul></li>`;
    }).join('')}</ul><p class="feature-settings-note">${h('设置始终显示，可随时恢复隐藏的功能。')}</p></div>`;
}

function settingsSectionContent() {
  switch (settingsSection) {
    case 'general': return `<div class="settings-card select-settings"><div><strong>${h('界面语言')}</strong><p>${h('选择后立即生效，下次启动会保留')}</p></div><select id="ui-language" aria-label="${h('界面语言')}" ${savingLanguage ? 'disabled' : ''}>${languages.map(language => `<option value="${language.id}" ${language.id === getLocale() ? 'selected' : ''}>${language.name}</option>`).join('')}</select></div>
    <div class="settings-card select-settings"><div><strong>${h('待办日期显示')}</strong><p>${h('在待办内容前显示创建日期，可用于主列表和紧凑列表。')}</p></div><select id="todo-date-display" aria-label="${h('待办日期显示')}" ${savingTodoDisplay || reloadingSettings || resettingSettings ? 'disabled' : ''}>${Object.entries(todoDateOptions).map(([value, label]) => `<option value="${value}" ${value === todoDateDisplay ? 'selected' : ''}>${h(label)}</option>`).join('')}</select></div>
    <div class="settings-card"><div><strong>${h("开机启动")}</strong><p>${h("登录系统后自动打开小助手")}</p></div><label class="switch"><input type="checkbox" id="autostart-toggle" ${autostart ? 'checked' : ''} ${updatingAutostart ? 'disabled' : ''} /><span></span></label></div>
    <div class="settings-card"><div><strong>${h("固定并置顶")}</strong><p>${h("锁定位置，显示在普通窗口上方")}</p></div><label class="switch"><input type="checkbox" id="pin-toggle" ${pinned ? 'checked' : ''} /><span></span></label></div>
    <div class="settings-note">${h("数据保存在本机。点击右上角 × 收起到系统托盘，小助手继续运行。托盘菜单可显示或退出应用。")}</div>`;
    case 'features': return featureSettings();
    case 'screenshot': case 'recording': return tools.settingsView(settingsSection);
    case 'shortcuts': return tools.shortcutSettingsView();
    case 'ai': return ai.settingsView();
    case 'terminal': return terminal.settingsView();
    case 'advanced': return `<div class="settings-card json-settings-card"><div><strong>${h('设置文件（JSON）')}</strong><p>${h('可直接编辑 settings.json，修正后重新加载即可生效。')}</p>${settingsFile ? `<p class="json-path">${esc(settingsFile.path)}</p>` : ''}</div><div class="json-settings-actions"><button data-action="edit-settings-json">${h('编辑 JSON')}</button><button data-action="open-settings-external">${h('外部编辑器打开')}</button><button data-action="reveal-settings-json">${h('打开文件夹')}</button><button data-action="reload-settings-json" ${reloadingSettings ? 'disabled' : ''}>${h('重新加载')}</button></div></div>
    <div class="settings-card json-settings-card"><div><strong>${h('数据备份与迁移')}</strong><p>${h('导出或恢复待办、图片、速记等数据库内容。设置文件和系统凭据另行保存。')}</p></div><div class="json-settings-actions"><button type="button" data-action="export-database" ${transferringDatabase ? 'disabled' : ''}>${h('导出数据')}</button><button type="button" data-action="import-database" ${transferringDatabase ? 'disabled' : ''}>${h('导入数据')}</button><button type="button" data-action="backup-database">${h('立即备份')}</button><button type="button" data-action="open-database-backups">${h('打开备份文件夹')}</button></div></div>
    <div class="settings-card reset-settings"><div><strong>${h('恢复默认设置')}</strong><p>${h('恢复窗口、语言、待办日期显示、功能显示和截图录屏偏好，保留业务数据与 AI 配置。')}</p></div><button type="button" class="open-button" data-action="reset-settings" ${resettingSettings ? 'disabled' : ''}>${h('恢复默认')}</button></div>`;
    case 'about': return about.view(appVersion);
  }
}

function settingsPage() {
  return `<div class="settings-layout"><nav class="settings-nav" aria-label="${h('设置分类')}">${settingsSections.map(section => `<button type="button" id="settings-nav-${section.id}" class="settings-nav-button ${settingsSection === section.id ? 'selected' : ''}" data-action="settings-section" data-section="${section.id}" aria-controls="settings-panel" ${settingsSection === section.id ? 'aria-current="page"' : ''}>${h(section.label)}</button>`).join('')}</nav>
    <section class="page-body settings-page" id="settings-panel" aria-labelledby="settings-nav-${settingsSection}">
      ${settingsFile?.error ? `<div class="settings-file-notice" role="alert"><strong>${h('配置文件有误，当前使用默认配置')}</strong><p>${esc(settingsFile.error)}</p><p>${h('原文件已保留，修正后重新加载。')}</p><div class="json-settings-actions"><button data-action="edit-settings-json">${h('编辑 JSON')}</button><button data-action="reload-settings-json" ${reloadingSettings ? 'disabled' : ''}>${h('重新加载')}</button></div></div>` : ''}
      ${settingsDeferred ? `<p class="settings-note" role="status">${h('部分设置将在当前任务结束后重新加载时生效')}</p>` : ''}
      ${settingsSectionContent()}
    </section></div>`;
}

function rememberSettingsSection(section: string) {
  if (!settingsSections.some(item => item.id === section)) return false;
  settingsSection = section as SettingsSection;
  try { localStorage.setItem('settings_section', settingsSection); } catch { /* Keep navigation usable without local storage. */ }
  return true;
}

function expanded() {
  return `<div class="shell expanded-shell${windowFullscreen ? ' window-fullscreen' : ''}">${topBar()}<div class="workspace-layout">
    <nav class="sidebar" aria-label="${h('主导航')}"><div class="sidebar-pages">${orderedPages().filter(p => p !== 'settings').map(sidebarButton).join('')}</div><div class="sidebar-bottom">${sidebarButton('settings')}</div></nav>
    <main class="main-content" data-page-content="${page}">${expandedContent()}</main>
  </div></div>${windowFullscreen ? '' : (['North', 'South', 'East', 'West', 'NorthWest', 'NorthEast', 'SouthWest', 'SouthEast'] as const).map(direction => `<div class="window-resize-handle resize-${direction}" data-resize="${direction}" aria-hidden="true"></div>`).join('')}`;
}

function expandedContent() {
  switch (page) {
    case 'document': return documentPage();
    case 'workbench': return workbenchPage();
    case 'terminal': return terminal.view();
    case 'tools': return tools.view();
    case 'ai': return ai.view();
    case 'settings': return settingsPage();
    case 'files':
    case 'browser':
    case 'editor': return '';
  }
}

function sidebarButton(p: Page) {
  const label = p === 'settings' ? tr('设置') : tr(featureGroups.find(group => group.id === p)!.label);
  const icons: Record<Page, string> = {
    document: '<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9Z"/><path d="M14 3v6h6M8 13h8M8 17h5"/>',
    workbench: '<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>',
    terminal: '<rect x="3" y="4" width="18" height="16" rx="3"/><path d="m7 9 3 3-3 3m6 0h4"/>',
    files: '<path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/>',
    browser: '<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18"/>',
    editor: '<path d="m8 7-5 5 5 5m8-10 5 5-5 5m-2-13-4 16"/>',
    tools: '<rect x="3" y="7" width="18" height="14" rx="3"/><path d="M8 7V5a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2M3 12h18M10 12v3h4v-3"/>',
    ai: '<path d="m12 3 2.5 6.5L21 12l-6.5 2.5L12 21l-2.5-6.5L3 12l6.5-2.5Z"/>',
    settings: '<path d="M4 6h5m4 0h7M4 12h9m4 0h3M4 18h2m4 0h10"/><circle cx="11" cy="6" r="2"/><circle cx="15" cy="12" r="2"/><circle cx="8" cy="18" r="2"/>',
  };
  return `<button type="button" class="sidebar-button ${page === p ? 'selected' : ''}" data-action="page" data-page="${p}" title="${esc(label)}" ${page === p ? 'aria-current="page"' : ''}><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${icons[p]}</svg><span class="sidebar-label">${esc(label)}</span>${p === 'tools' ? `<span class="tools-recording-dot recording-dot" ${tools.recording ? '' : 'hidden'} aria-label="${h('正在录屏')}"></span>` : ''}</button>`;
}

function iconView() {
  return `<div class="mini-stage"><button class="mini-orb" data-action="expand" title="${h("点击展开，拖动可移动小图标")}" aria-label="${h("点击展开，拖动可移动小图标")}">${svgIcon('sparkle')}${aiBadge()}</button>
    <div class="orbit-actions">
      <button class="orbit up" data-action="expand" title="${h("展开")}">${svgIcon('expand')}<small>${h("展开")}</small></button>
      ${visibility.todo ? `<button class="orbit right" data-action="new-todo" title="${h("新增待办")}">${svgIcon('add')}<small>${h("新增")}</small></button>` : ''}
      <button class="orbit down ${pinned ? 'on' : ''}" data-action="pin" title="${pinned ? tr("解除固定") : tr("固定")}" aria-pressed="${pinned}">${svgIcon('pin')}<small>${h("固定")}</small></button>
      ${visibility.todo ? `<button class="orbit left" data-action="compact" title="${h("紧凑列表")}">${svgIcon('list')}<small>${h("紧凑")}</small></button>` : ''}
    </div>
  </div>`;
}

function compactView() {
  const visibleTodos = filterTodosByTag(todos, activeTodoTag);
  const filtered = activeTodoTag !== 'all';
  const remaining = visibleTodos.filter(t => !t.completed).length;
  const datePrefix = todoDatePrefix(todoDateDisplay);
  return `<div class="shell compact-shell"><header class="compact-head" data-drag><span class="compact-brand"><span class="compact-logo">${svgIcon('sparkle')}${aiBadge()}</span><span>${h("待办")}</span><small>${remaining} ${h("项待完成")}</small></span><div class="window-actions"><button class="icon-button ${pinned ? 'active' : ''}" data-action="pin" title="${pinned ? tr("解除固定与置顶") : tr("固定位置并置顶")}" aria-label="${pinned ? tr("解除固定与置顶") : tr("固定位置并置顶")}" aria-pressed="${pinned}">${svgIcon('pin')}</button><button class="icon-button" data-action="icon" title="${h("收起为桌面小图标")}" aria-label="${h("收起为桌面小图标")}">${svgIcon('collapse')}</button><button class="icon-button" data-action="hide-to-tray" title="${h("收起到系统托盘")}" aria-label="${h("收起到系统托盘")}">${svgIcon('close')}</button></div></header>
    ${todoTagFilter(todoTags, activeTodoTag)}
    <div class="compact-list scroll-area">${visibleTodos.length ? compactTodoRows(visibleTodos, datePrefix, todoTags, filtered) : `<div class="compact-empty">${h(filtered ? '没有符合标签筛选的待办' : '还没有待办，点击下方新增')}</div>`}</div>
    <div class="compact-foot"><button data-action="expand">${h("展开主界面")}</button><button data-action="new-todo">${h("＋ 新增")}</button><button data-action="minimize">${h("最小化")}</button></div>
    ${compactTodoOpen ? `<dialog class="compact-todo-dialog" aria-labelledby="compact-todo-title"><div class="compact-dialog-heading"><strong id="compact-todo-title">${h("新增待办")}</strong><button class="icon-button" data-action="cancel-compact-todo" title="${h("关闭")}" aria-label="${h("关闭新增待办")}" ${savingTodo ? 'disabled' : ''}>${svgIcon('close')}</button></div>${todoForm(todoComposer(), false)}</dialog>` : ''}
  </div>`;
}

function normalizeNavigation() {
  if (page !== 'settings' && !groupState(visibility,page).visible) page = orderedFeatures().find(group=>groupState(visibility,group.id).visible)?.id ?? 'settings';
  if (!visibility[documentSection]) documentSection = visibility.todo ? 'todo' : 'note';
  if (!visibility[workbenchSection]) workbenchSection = visibility.project ? 'project' : 'app';
  terminal.setAiVisible(visibility.aiChat);
  tools.setVisibleSections(orderedFeatures().find(group => group.id === 'tools')!.children.filter(child => visibility[child.id]).map(child => child.id));
}

const scrollPositions = new Map<string, { top: number; bottom: boolean }>();
const settingsScrollPositions = new Map<SettingsSection, number>();
let renderedSettingsSection = settingsSection;
let renderedPage: Page = page;
function render() {
  if (draggedTodo !== null) clearTodoDrag();
  normalizeNavigation();
  app.querySelectorAll<HTMLElement>('.scroll-area,.tools-content,.capture-panel').forEach(el => {
    scrollPositions.set(`${renderedPage}:${el.dataset.scrollKey ?? el.className}`, { top: el.scrollTop, bottom: el.scrollHeight - el.scrollTop - el.clientHeight < 70 });
  });
  renderedPage = page;
  const active = document.activeElement;
  const focus = active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement ? { id: active.id, start: active.selectionStart, end: active.selectionEnd } : null;
  const oldSettingsBody = app.querySelector('.settings-page');
  if (oldSettingsBody) settingsScrollPositions.set(renderedSettingsSection, oldSettingsBody.scrollTop);
  const settingsScroll = settingsScrollPositions.get(settingsSection) ?? 0;
  const settingsNavScroll = app.querySelector('.settings-nav')?.scrollTop ?? 0;
  const sidebarScroll = app.querySelector('.sidebar-pages')?.scrollTop ?? 0;
  renderedSettingsSection = settingsSection;
  const focusedFeature = document.activeElement instanceof HTMLInputElement ? document.activeElement.dataset.feature : undefined;
  app.querySelectorAll('.toast').forEach(element => element.remove());
  terminal.beforeRender();
  const focusedEditor = editor.hasFocus;
  appView.innerHTML = (mode === 'expanded' ? expanded() : mode === 'compact' ? compactView() : iconView()) + (notice ? `<div class="toast" role="status">${esc(notice)}</div>` : '');
  files.mount(appView.querySelector('[data-page-content="files"]'));
  browser.mount(appView.querySelector('[data-page-content="browser"]'));
  editor.mount(appView.querySelector('[data-page-content="editor"]'), focusedEditor);
  const sidebar = appView.querySelector('.sidebar-pages');
  if (sidebar) sidebar.scrollTop = sidebarScroll;
  syncEntryDialog();
  if (page === 'settings' && settingsFile?.error) {
    app.querySelectorAll<HTMLInputElement | HTMLButtonElement | HTMLSelectElement | HTMLTextAreaElement>('.settings-page input,.settings-page button,.settings-page select,.settings-page textarea').forEach(control => {
      if (!control.closest('.json-settings-card,.settings-file-notice')) control.disabled = true;
    });
  }
  ai.restoreEditor();
  app.querySelectorAll<HTMLElement>('.scroll-area,.tools-content,.capture-panel').forEach(el => {
    const old = scrollPositions.get(`${page}:${el.dataset.scrollKey ?? el.className}`);
    if (old) el.scrollTop = el.classList.contains('ai-messages') && old.bottom ? el.scrollHeight : old.top;
    else if (el.classList.contains('ai-messages')) el.scrollTop = el.scrollHeight;
  });
  if (focus?.id) {
    const input = document.getElementById(focus.id);
    if (input instanceof HTMLInputElement || input instanceof HTMLTextAreaElement) {
      input.focus({ preventScroll: true });
      if (focus.start !== null && focus.end !== null) input.setSelectionRange(focus.start, focus.end);
    }
  }
  for (const group of featureGroups) {
    const input = app.querySelector<HTMLInputElement>(`[data-feature="${group.id}"]`);
    if (input) input.indeterminate = groupState(visibility, group.id).partial;
  }
  const settingsBody = app.querySelector('.settings-page');
  if (settingsBody) settingsBody.scrollTop = settingsScroll;
  const settingsNav = app.querySelector('.settings-nav');
  if (settingsNav) settingsNav.scrollTop = settingsNavScroll;
  if (focusedFeature) app.querySelector<HTMLInputElement>(`[data-feature="${focusedFeature}"]`)?.focus({ preventScroll: true });
  tools.afterRender();
  terminal.afterRender();
  const dialog = app.querySelector<HTMLDialogElement>('.compact-todo-dialog');
  if (dialog) { dialog.showModal(); dialog.querySelector<HTMLTextAreaElement>('textarea')?.focus(); }
  keepConfirmationOnTop();
}

function closeCompactTodo() {
  if (savingTodo) return;
  compactTodoOpen = false;
  todoError = '';
  render();
  app.querySelector<HTMLButtonElement>('.compact-foot [data-action="new-todo"]')?.focus();
}

function closeEntryMenus() {
  app.querySelector('.entry-popover')?.remove();
  app.querySelectorAll<HTMLElement>('.entry-row .row-menu[aria-expanded="true"]').forEach(button => { button.setAttribute('aria-expanded', 'false'); });
}

function toggleEntryMenu(button: HTMLElement) {
  const shouldOpen = button.getAttribute('aria-expanded') !== 'true';
  closeEntryMenus();
  if (!shouldOpen) return;
  const kind = button.dataset.kind as Kind;
  const id = Number(button.dataset.id);
  const entry = (kind === 'project' ? projects : apps).find(item => item.id === id);
  const shell = app.querySelector<HTMLElement>('.shell');
  if (!entry || !shell) return;
  const menu = document.createElement('div');
  menu.className = kind === 'project' ? 'entry-popover project-popover' : 'entry-popover';
  menu.setAttribute('role', 'group');
  menu.setAttribute('aria-label', tr("{0}的操作", [entry.name]));
  const projectActions = kind === 'project' ? `<button data-action="project-git-status" data-id="${id}">${h('Git 管理')}</button>
    <button data-action="open-project-folder" data-id="${id}">${h('打开文件夹')}</button>
    ${visibility.terminalSessions && computers.some(computer => computer.isCurrent && computer.platform === 'windows') ? `<button data-action="open-project-cmd" data-id="${id}">${h('在终端打开 CMD')}</button>` : ''}` : '';
  menu.innerHTML = `${projectActions}<button data-action="edit-entry" data-id="${id}" data-kind="${kind}">${h("编辑")}</button><button class="danger" data-action="remove-entry" data-id="${id}" data-kind="${kind}">${h("删除")}</button>`;
  app.append(menu);
  const anchor = button.getBoundingClientRect();
  const bounds = shell.getBoundingClientRect();
  const popup = menu.getBoundingClientRect();
  const left = Math.max(bounds.left + 8, Math.min(anchor.right - popup.width, bounds.right - popup.width - 8));
  const below = anchor.bottom + 6 + popup.height <= bounds.bottom - 8;
  menu.style.left = `${left}px`;
  menu.style.top = `${below ? anchor.bottom + 6 : anchor.top - popup.height - 6}px`;
  button.setAttribute('aria-expanded', 'true');
}

async function transferDatabase(action: 'export' | 'import') {
  if (transferringDatabase) return;
  transferringDatabase = true;
  render();
  try {
    const name = tr('SQLite 数据库');
    if (action === 'export') {
      const path = await save({
        title: tr('导出数据'),
        filters: [{ name, extensions: ['sqlite3'] }],
        defaultPath: `desktop-assistant-${Date.now()}.sqlite3`,
      });
      if (path) {
        await invoke('export_database', { path });
        toast(tr('数据已导出'));
      }
      return;
    }

    const path = await open({ title: tr('导入数据'), multiple: false, filters: [{ name, extensions: ['sqlite3', 'db'] }] });
    if (!path) return;
    const preview = await invoke<{ token: string; todos: number; notes: number; images: number }>('preview_database_import', { path });
    const accepted = await confirmDialog(
      tr('备份包含 {0} 条待办、{1} 条速记和 {2} 张待办图片。下次启动将先备份当前数据库，再用所选备份替换它。确认后应用会退出，请从桌面或开始菜单重新打开。', [preview.todos, preview.notes, preview.images]),
      { title: tr('导入数据'), okLabel: tr('确认导入并退出'), destructive: true },
    );
    if (accepted) await invoke('queue_database_import', { token: preview.token });
    else await invoke('discard_database_import', { token: preview.token });
  } finally {
    transferringDatabase = false;
    render();
  }
}

async function runAction(action: string, button: HTMLElement) {
  if (action === 'settings-section') {
    if (!rememberSettingsSection(button.dataset.section ?? '')) return;
    render();
    const selected = app.querySelector<HTMLButtonElement>(`#settings-nav-${settingsSection}`);
    selected?.focus({ preventScroll: true });
    selected?.scrollIntoView({ block: 'nearest' });
    return;
  }
  if (action === 'reset-settings') {
    if (resettingSettings) return;
    resettingSettings = true;
    render();
    try {
      if (!await confirmDialog(tr('恢复窗口大小、语言、待办日期显示、功能顺序、置顶、开机启动、快捷键及截图录屏偏好？待办、速记、项目、应用、提醒、历史记录及 AI 配置会保留。'), { title: tr('恢复默认设置'), kind: 'warning', okLabel: tr('恢复默认') })) return;
      const file = await invoke<SettingsDocument>('read_settings_file');
      const current = JSON.parse(file.content);
      const defaults = JSON.parse(file.defaults);
      defaults.ai_config_v2 = current.ai_config_v2;
      defaults.autostart = false;
      await invoke('save_settings_json', { content: JSON.stringify(defaults, null, 2), expected: file.content });
      expandedSize = [...defaultExpandedSize];
      localStorage.removeItem('expanded_window_size');
      rememberSettingsSection('general');
      settingsScrollPositions.clear();
      await reloadFileSettings();
      await applyMode('expanded');
      await centerMainWindow();
      toast(tr('已恢复默认设置'));
    } finally { resettingSettings = false; render(); }
    return;
  }
  if (action === 'open-project-repository') {
    await invoke('open_project_repository');
    return;
  }
  if (action === 'check-app-updates') {
    await about.checkForUpdate();
    return;
  }
  if (action === 'open-latest-release') {
    await invoke('open_latest_release');
    return;
  }
  if (action === 'capture-settings') {
    const kind = button.dataset.kind;
    if (kind !== 'screenshot' && kind !== 'recording') return;
    rememberSettingsSection(kind);
    page = 'settings'; render();
    await saveSetting('page', page);
    await reloadFileSettings();
    const body = app.querySelector<HTMLElement>('.settings-page');
    const target = app.querySelector<HTMLElement>(`#capture-settings-${kind}`);
    if (body && target) {
      body.scrollTop += target.getBoundingClientRect().top - body.getBoundingClientRect().top - 12;
      target.focus({ preventScroll: true });
    }
    return;
  }
  if (action === 'ai-model-settings') {
    if (!ai.prepareModelSettings()) return;
    rememberSettingsSection('ai');
    page = 'settings'; render();
    await saveSetting('page', page); return;
  }
  if (action === 'ai-configure') {
    rememberSettingsSection('ai');
    page='settings'; render(); ai.openConfiguration(); render();
    await saveSetting('page',page); return;
  }
  if (await ai.action(action, button)) return;
  if (await tools.action(action, button)) return;
  const id = Number(button.dataset.id);
  switch (action) {
    case 'edit-settings-json': await openSettingsEditor(() => reloadFileSettings()); break;
    case 'open-settings-external': await invoke('open_settings_external'); break;
    case 'reveal-settings-json': await invoke('read_settings_file'); await invoke('reveal_settings_file'); break;
    case 'backup-database':
      button.setAttribute('disabled', '');
      try { await invoke('backup_database_now'); toast(tr('已备份数据库')); }
      finally { button.removeAttribute('disabled'); }
      break;
    case 'open-database-backups': await invoke('open_database_backups'); break;
    case 'export-database': await transferDatabase('export'); break;
    case 'import-database': await transferDatabase('import'); break;
    case 'reload-settings-json': await reloadFileSettings(); break;
    case 'page':
      if (draft && (draft.name || draft.target || draft.editor) && !await confirmDialog(tr("当前项目或应用尚未保存，确定离开吗？"))) break;
      if (computerDraft?.name && !await confirmDialog(tr("电脑档案尚未保存，确定离开吗？"))) break;
      page = button.dataset.page as Page; if (page === 'tools') tools.showHome(); search = ''; draft = null; computerDraft = null; await saveSetting('page', page); render(); void refreshProjectHeads(); if (page === 'settings') await reloadFileSettings(); break;
    case 'document-section':
      documentSection = button.dataset.section as DocumentSection;
      await saveSetting('document_section', documentSection);
      render(); break;
    case 'workbench-section':
      if (draft && (draft.name || draft.target || draft.editor) && !await confirmDialog(tr("当前入口尚未保存，确定切换吗？"))) break;
      workbenchSection = button.dataset.section as Kind; draft = null; search = '';
      await saveSetting('workbench_section', workbenchSection); render(); void refreshProjectHeads(); break;
    case 'select-computer':
      if (draft && (draft.name || draft.target || draft.editor) && !await confirmDialog(tr("当前入口尚未保存，确定切换吗？"))) break;
      if (computerDraft?.name && !await confirmDialog(tr("电脑档案尚未保存，确定切换吗？"))) break;
      selectedComputerId = button.dataset.computerId ?? ''; draft = null; search = ''; computerDraft = null;
      await saveSetting('selected_computer_id', selectedComputerId);
      await refresh(); break;
    case 'new-computer':
      if (draft && (draft.name || draft.target || draft.editor) && !await confirmDialog(tr("当前入口尚未保存，确定添加电脑吗？"))) break;
      draft = null;
      computerDraft = { name: '', platform: computers.find(c => c.isCurrent)?.platform ?? 'windows' };
      render(); app.querySelector<HTMLInputElement>('#computer-name')?.focus(); break;
    case 'rename-computer': {
      const computer = computers.find(c => c.id === selectedComputerId);
      if (computer) { computerDraft = { id: computer.id, name: computer.name, platform: computer.platform }; render(); app.querySelector<HTMLInputElement>('#computer-name')?.focus(); }
      break;
    }
    case 'cancel-computer': computerDraft = null; render(); break;
    case 'delete-computer': {
      const computer = computers.find(c => c.id === selectedComputerId);
      if (!computer || computer.isCurrent || !await confirmDialog(tr("删除电脑档案“{0}”及其项目、应用入口？", [computer.name]), { title: tr("删除电脑档案"), kind: 'warning', okLabel: tr("删除"), destructive: true })) break;
      await invoke('delete_computer', { id: computer.id });
      selectedComputerId = computers.find(c => c.isCurrent)?.id ?? '';
      await saveSetting('selected_computer_id', selectedComputerId);
      await refresh(); toast(tr("电脑档案已删除")); break;
    }
    case 'expand': await applyMode('expanded'); break;
    case 'icon': await applyMode('icon'); break;
    case 'compact': await applyMode('compact'); break;
    case 'window-fullscreen':
      if (applyingMode || changingWindowFullscreen) break;
      button.setAttribute('disabled', '');
      try { await setWindowFullscreen(!windowFullscreen); }
      finally {
        render();
        app.querySelector<HTMLButtonElement>('[data-action="window-fullscreen"]')?.focus({ preventScroll: true });
      }
      break;
    case 'pin': await togglePin(); break;
    case 'minimize': await windowRef.minimize(); break;
    case 'hide-to-tray': await windowRef.hide(); break;
    case 'new-todo':
      if (!visibility.todo) break;
      if (mode === 'compact') { compactTodoOpen = true; todoError = ''; render(); break; }
      page = 'document'; documentSection = 'todo'; todoError = '';
      if (mode !== 'expanded') await applyMode('expanded'); else render();
      app.querySelector<HTMLTextAreaElement>('#todo-draft-text')?.focus();
      await Promise.all([saveSetting('page', 'document'), saveSetting('document_section', 'todo')]);
      break;
    case 'cancel-compact-todo': closeCompactTodo(); break;
    case 'edit-note': {
      const note = notes.find(item => item.id === id);
      if (!note) break;
      if (noteDraft.trim() && editingNoteId !== id && !await confirmDialog(tr("当前输入的速记尚未保存，确定改为编辑这条吗？"))) break;
      editingNoteId = id; noteDraft = note.content; noteError = ''; render();
      app.querySelector<HTMLTextAreaElement>('#note-form textarea')?.focus();
      break;
    }
    case 'cancel-note-edit': noteDraft = ''; noteError = ''; editingNoteId = null; render(); break;
    case 'delete-note': {
      const note = notes.find(item => item.id === id);
      if (!note || !await confirmDialog(tr("删除这条速记？"), { title: tr("删除速记"), kind: 'warning', okLabel: tr("删除"), destructive: true })) break;
      await invoke('delete_note', { id });
      noteRevision++;
      notes = notes.filter(item => item.id !== id);
      if (editingNoteId === id) { editingNoteId = null; noteDraft = ''; noteError = ''; }
      render(); toast(tr("速记已删除")); break;
    }
    case 'toggle-todo':
      await invoke('set_todo_completed', { id, completed: !todos.find(t => t.id === id)?.completed });
      await refresh(); break;
    case 'create-todo-tag':
    case 'manage-todo-tags': {
      const editing = action === 'manage-todo-tags';
      if (savingTodo || (editing && !todoTags.length)) break;
      openTodoTagEditor(app, tag => {
        todoTagsRevision++;
        if (editing) {
          todoTags = todoTags.map(item => item.id === tag.id ? tag : item);
        } else {
          todoTags = [...todoTags, tag];
          draftTagIds = [...draftTagIds, tag.id];
        }
        render();
      }, () => (app.querySelector<HTMLButtonElement>(`[data-action="${action}"]`)
        ?? app.querySelector<HTMLButtonElement>('[data-action="create-todo-tag"]'))?.focus({ preventScroll: true }), editing ? {
        tags: todoTags,
        onDeleted: id => {
          todoTagsRevision++;
          todoRevision++;
          todoTags = todoTags.filter(tag => tag.id !== id);
          draftTagIds = draftTagIds.filter(tagId => tagId !== id);
          todos = todos.map(todo => todo.tagIds?.includes(id)
            ? { ...todo, tagIds: todo.tagIds.filter(tagId => tagId !== id) }
            : todo);
          if (activeTodoTag === id || !todoTags.length) activeTodoTag = 'all';
          render();
        },
      } : undefined);
      break;
    }
    case 'edit-todo': {
      const todo = todos.find(item => item.id === id);
      if (todo) openTodoEditor(app, todo, saved => {
        todoRevision++;
        todos = todos.map(item => item.id === saved.id ? saved : item);
        render();
        toast(tr('待办已更新'));
      }, todoTags);
      break;
    }
    case 'view-todo-images': {
      const todo = todos.find(item => item.id === id);
      if (todo?.imageIds?.length) openTodoImages(app, todo.id, todo.imageIds);
      break;
    }
    case 'todo-jump': {
      const heading = document.getElementById(`todo-date-${button.dataset.group}`);
      heading?.focus({ preventScroll: true });
      heading?.scrollIntoView({ block: 'start' });
      break;
    }
    case 'delete-todo': {
      const todo = todos.find(t => t.id === id);
      if (!todo || !await confirmDialog(tr("删除待办“{0}”？", [todo.text || tr('图片待办')]), { title: tr("删除待办"), kind: 'warning', okLabel: tr("删除"), destructive: true })) break;
      await invoke('delete_todo', { id });
      todoRevision++;
      todos = todos.filter(item => item.id !== id).map(item => item.parentId === id ? { ...item, parentId: todo.parentId } : item);
      render(); toast(tr("待办已删除")); break;
    }
    case 'new-entry':
      if (savingEntry || pickingEntry) break;
      entryError = ''; draft = { kind: button.dataset.kind as Kind, name: '', target: '', editor: '' }; render(); break;
    case 'entry-menu': toggleEntryMenu(button); break;
    case 'open-project-editor': {
      const project = projects.find(item => item.id === id && item.computerId === selectedComputerId);
      if (!project) break;
      if (!visibility.codeWorkspace) {
        toast(tr('请先在「功能显示」中启用代码编辑器'));
        break;
      }
      if (computerDraft?.name && !await confirmDialog(tr('电脑档案尚未保存，确定离开吗？'))) break;
      button.setAttribute('disabled', '');
      try {
        const workspace = await invoke<EditorProject>('open_workbench_project', { id });
        if (page !== 'workbench' || mode !== 'expanded' || workbenchSection !== 'project' || selectedComputerId !== project.computerId) break;
        page = 'editor';
        search = '';
        computerDraft = null;
        render();
        await Promise.all([editor.openProject(workspace), saveSetting('page', 'editor')]);
      } finally { button.removeAttribute('disabled'); }
      break;
    }
    case 'open-configured-editor': {
      if (savingEntry || pickingEntry) break;
      const project = projects.find(item => item.id === id && item.computerId === selectedComputerId);
      if (!project) break;
      if (!project.editor?.trim()) {
        editWorkspaceEntry(project, true);
        break;
      }
      await invoke('launch_configured_project_editor', { id });
      await refresh();
      toast(tr('已发送打开请求'));
      break;
    }
    case 'open-project-folder': await invoke('open_project_folder', { id }); break;
    case 'open-project-cmd': {
      const project = projects.find(item => item.id === id);
      if (!project || !visibility.terminalSessions) break;
      if (computerDraft?.name && !await confirmDialog(tr("电脑档案尚未保存，确定离开吗？"))) break;
      page = 'terminal';
      search = '';
      computerDraft = null;
      render();
      await Promise.all([saveSetting('page', page), terminal.openProject(project)]);
      break;
    }
    case 'refresh-project-status': {
      button.setAttribute('disabled', '');
      try { await refreshProjectHeads(true); toast(tr('已刷新项目状态')); }
      finally { button.removeAttribute('disabled'); }
      break;
    }
    case 'project-git-status': {
      const project = projects.find(item => item.id === id);
      if (project) openProjectGitStatus(id, project.name, refreshProjectHeads);
      break;
    }
    case 'project-git-branches': {
      const project = projects.find(item => item.id === id);
      if (!project) break;
      await openProjectBranches(id, project.name, head => {
        if (head) {
          projectHeads.set(project.target, head);
          render();
          app.querySelector<HTMLButtonElement>(`.project-branch[data-id="${id}"]`)?.focus({ preventScroll: true });
        }
        toast(head ? tr('已切换到分支 {0}', [gitHeadLabel(head)]) : tr('已切换分支'));
        void refreshProjectHeads();
      }, refreshProjectHeads);
      break;
    }
    case 'edit-entry': {
      if (savingEntry || pickingEntry) break;
      const kind = button.dataset.kind as Kind;
      const entry = (kind === 'project' ? projects : apps).find(x => x.id === id);
      if (entry) editWorkspaceEntry(entry);
      break;
    }
    case 'cancel-entry': closeEntryDialog(); break;
    case 'pick-target':
    case 'pick-editor': {
      if (!draft || savingEntry || pickingEntry) break;
      const activeDraft = draft;
      const directory = action === 'pick-target' && draft.kind === 'project';
      pickingEntry = true; syncEntryDialog();
      try {
        const selected = await open({ multiple: false, directory, title: directory ? tr("选择项目文件夹") : tr("选择程序或应用") });
        if (typeof selected === 'string' && draft === activeDraft) {
          const field = action === 'pick-editor' ? 'editor' : 'target';
          draft[field] = selected;
          if (field === 'target' && !draft.name) draft.name = selected.replace(/[\\/]+$/, '').split(/[\\/]/).pop() ?? '';
          entryError = '';
        }
      } catch (error) { entryError = errorText(error); }
      finally { pickingEntry = false; render(); }
      break;
    }
    case 'delete-entry':
      if (draft?.id && await confirmDialog(tr("从小助手移除“{0}”？磁盘文件不会删除。", [draft.name]), { title: tr("移除入口"), kind: 'warning', okLabel: tr("移除"), destructive: true })) {
        await invoke('delete_launcher', { id: draft.id }); draft = null; await refresh(); toast(tr("入口已移除"));
      }
      break;
    case 'remove-entry': {
      const kind = button.dataset.kind as Kind;
      const entry = (kind === 'project' ? projects : apps).find(item => item.id === id);
      if (!entry || !await confirmDialog(tr("从小助手移除“{0}”？磁盘文件不会删除。", [entry.name]), { title: tr("移除入口"), kind: 'warning', okLabel: tr("移除"), destructive: true })) break;
      await invoke('delete_launcher', { id });
      if (draft?.id === id && draft.kind === kind) draft = null;
      await refresh(); toast(tr("入口已移除")); break;
    }
    case 'launch': await invoke('launch_entry', { id }); await refresh(); toast(tr("已发送打开请求")); break;
  }
}

async function persistFeatureOrder(next: FeatureOrder) {
  if (savingFeatureOrder || savingVisibility || settingsFile?.error || JSON.stringify(next)===JSON.stringify(featureOrder)) return;
  savingFeatureOrder=true;
  app.querySelectorAll<HTMLInputElement>('[data-feature]').forEach(input=>input.disabled=true);
  try { await saveSetting('feature_order',JSON.stringify(next)); featureOrder=next; }
  catch (error) { toast(tr('保存排序失败：{0}',[errorText(error)])); }
  finally { savingFeatureOrder=false; render(); }
}
let featureDrag: { id: string; parent: string } | null = null;
const todoDropTarget = (event: Event) => (event.target as HTMLElement).closest<HTMLElement>('[data-todo-drop]');
function clearTodoDrag() {
  draggedTodo = null;
  app.classList.remove('todo-dragging');
  app.querySelector('.todo-drop-active')?.classList.remove('todo-drop-active');
}
app.addEventListener('dragstart', event => {
  const handle = (event.target as HTMLElement).closest<HTMLElement>('[data-todo-drag]');
  if (!handle || !event.dataTransfer) return;
  if (movingTodo) { event.preventDefault(); return; }
  draggedTodo = Number(handle.dataset.todoDrag);
  event.dataTransfer.effectAllowed = 'move';
  event.dataTransfer.setData('application/x-assistant-todo', String(draggedTodo));
  app.classList.add('todo-dragging');
});
app.addEventListener('dragover', event => {
  if (draggedTodo === null) return;
  const target = todoDropTarget(event);
  const active = app.querySelector('.todo-drop-active');
  if (active !== target) active?.classList.remove('todo-drop-active');
  if (!target) return;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move';
  target.classList.add('todo-drop-active');
});
app.addEventListener('dragend', clearTodoDrag);
app.addEventListener('drop', async event => {
  const target = todoDropTarget(event);
  const id = draggedTodo;
  if (!target || id === null || movingTodo) return;
  event.preventDefault();
  const parentId = target.dataset.todoDrop === 'root' ? null : Number(target.dataset.todoDrop);
  clearTodoDrag();
  movingTodo = true;
  try {
    await invoke('move_todo', { id, parentId });
    todoRevision++;
    await refresh();
  } catch (error) { toast(tr(errorText(error))); }
  finally { movingTodo = false; }
});
const clearFeatureDrag = () => app.querySelectorAll('.order-before,.order-after,.order-dragging').forEach(node=>node.classList.remove('order-before','order-after','order-dragging'));
app.addEventListener('focusin', event => tools.shortcutFocus(event.target as HTMLElement));
app.addEventListener('focusout', event => tools.shortcutFocus(event.relatedTarget as HTMLElement | null));
app.addEventListener('dragstart', event=>{
  const handle=(event.target as HTMLElement).closest<HTMLElement>('[data-order-handle]');
  if (!handle) return;
  if (savingFeatureOrder || savingVisibility || settingsFile?.error) { event.preventDefault();return; }
  const row=handle.closest<HTMLElement>('[data-order-id]')!;
  featureDrag={id:row.dataset.orderId!,parent:row.dataset.orderParent!};
  event.dataTransfer?.setData('text/plain',featureDrag.id);
  if(event.dataTransfer) event.dataTransfer.effectAllowed='move';
  row.querySelector('.feature-order-row')?.classList.add('order-dragging');
});
app.addEventListener('dragover', event=>{
  const row=(event.target as HTMLElement).closest<HTMLElement>('[data-order-id]');
  if(!featureDrag || !row || row.dataset.orderParent!==featureDrag.parent || row.dataset.orderId===featureDrag.id) return;
  event.preventDefault(); if(event.dataTransfer) event.dataTransfer.dropEffect='move';
  clearFeatureDrag();
  const line=row.querySelector<HTMLElement>('.feature-order-row')!;
  line.classList.add(event.clientY>line.getBoundingClientRect().top+line.offsetHeight/2?'order-after':'order-before');
});
app.addEventListener('drop', event=>{
  const row=(event.target as HTMLElement).closest<HTMLElement>('[data-order-id]');
  const source=featureDrag;featureDrag=null;
  if(source && row && row.dataset.orderParent===source.parent) {
    event.preventDefault();
    const line=row.querySelector<HTMLElement>('.feature-order-row')!;
    const after=event.clientY>line.getBoundingClientRect().top+line.offsetHeight/2;
    void persistFeatureOrder(moveFeature(featureOrder,source.id,row.dataset.orderId!,after));
  }
  clearFeatureDrag();
});
app.addEventListener('dragend',()=>{featureDrag=null;clearFeatureDrag();});
app.addEventListener('keydown',event=>{
  const handle=(event.target as HTMLElement).closest<HTMLElement>('[data-order-handle]');
  if(!handle || !event.altKey || !['ArrowUp','ArrowDown'].includes(event.key)) return;
  event.preventDefault();
  const row=handle.closest<HTMLElement>('[data-order-id]')!;
  const peers=Array.from(row.parentElement!.children) as HTMLElement[];
  const target=peers[peers.indexOf(row)+(event.key==='ArrowUp'?-1:1)];
  if(target) void persistFeatureOrder(moveFeature(featureOrder,row.dataset.orderId!,target.dataset.orderId!,event.key==='ArrowDown')).then(()=>app.querySelector<HTMLElement>(`[data-order-handle="${row.dataset.orderId}"]`)?.focus());
});

app.addEventListener('click', async event => {
  const removeImage = (event.target as HTMLElement).closest<HTMLButtonElement>('#todo-form [data-remove-todo-image]');
  if (removeImage && !savingTodo && !pastingTodoImages) {
    const index = Number(removeImage.dataset.removeTodoImage);
    if (!todoImages[index]) return;
    releaseTodoImages([todoImages[index]]);
    todoImages = todoImages.filter((_, position) => position !== index);
    todoError = '';
    render();
    app.querySelector<HTMLTextAreaElement>('#todo-draft-text')?.focus({ preventScroll: true });
    return;
  }
  const button = (event.target as HTMLElement).closest<HTMLElement>('[data-action]');
  if (!button) { closeEntryMenus(); return; }
  if (button.matches('a')) event.preventDefault();
  if (button.dataset.action !== 'entry-menu') closeEntryMenus();
  if (button.classList.contains('mini-orb') && suppressMiniExpand) { suppressMiniExpand = false; return; }
  try { await runAction(button.dataset.action!, button); }
  catch (error) { toast(errorText(error)); }
});

window.addEventListener('keydown', event => {
  tools.keydown(event);
  if (event.key === 'Escape') closeEntryMenus();
});

app.addEventListener('cancel', event => {
  if ((event.target as HTMLElement).matches('.entry-dialog')) {
    event.preventDefault(); closeEntryDialog(); return;
  }
  if ((event.target as HTMLElement).matches('.compact-todo-dialog')) {
    event.preventDefault();
    closeCompactTodo();
  }
}, true);

app.addEventListener('scroll', closeEntryMenus, true);
app.addEventListener('keydown', event => {
  const button = (event.target as HTMLElement).closest<HTMLButtonElement>('.settings-nav-button');
  if (!button || !['ArrowUp', 'ArrowDown', 'Home', 'End'].includes(event.key)) return;
  const buttons = Array.from(app.querySelectorAll<HTMLButtonElement>('.settings-nav-button'));
  const index = buttons.indexOf(button);
  const next = event.key === 'Home' ? 0 : event.key === 'End' ? buttons.length - 1 : (index + (event.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length;
  event.preventDefault();
  buttons[next]?.click();
});
window.addEventListener('resize', closeEntryMenus);
window.addEventListener('focus', () => { void refreshProjectHeads(); });

app.addEventListener('mousedown', event => {
  if (pinned || windowFullscreen || changingWindowFullscreen || event.button !== 0) return;
  const target = event.target as HTMLElement;
  if (target.closest('button, input, textarea, select, a')) return;
  if (target.closest('[data-drag]')) void windowRef.startDragging();
});

app.addEventListener('pointerdown', event => {
  const direction = (event.target as HTMLElement).closest<HTMLElement>('[data-resize]')?.dataset.resize;
  if (event.button === 0 && mode === 'expanded' && direction) {
    event.preventDefault();
    const directions = ['North', 'South', 'East', 'West', 'NorthWest', 'NorthEast', 'SouthWest', 'SouthEast'] as const;
    const edge = directions.find(value => value === direction);
    if (edge) void windowRef.startResizeDragging(edge).catch(error => toast(errorText(error)));
    return;
  }
  if (event.button !== 0 || !(event.target as HTMLElement).closest('.mini-orb')) return;
  suppressMiniExpand = false;
  if (!pinned) miniDragStart = { x: event.screenX, y: event.screenY };
});

window.addEventListener('pointermove', event => {
  if (!miniDragStart || !(event.buttons & 1)) return;
  if (Math.hypot(event.screenX - miniDragStart.x, event.screenY - miniDragStart.y) < 5) return;
  miniDragStart = null;
  suppressMiniExpand = true;
  void windowRef.startDragging().catch(error => toast(errorText(error)));
});

window.addEventListener('pointerup', () => { miniDragStart = null; });

app.addEventListener('paste', async event => {
  const form = (event.target as HTMLElement).closest<HTMLFormElement>('#todo-form');
  if (!form) return;
  const files = pastedImages(event);
  if (!files.length) return;
  event.preventDefault();
  if (savingTodo || pastingTodoImages) return;
  pastingTodoImages = true;
  todoError = '';
  render();
  try {
    todoImages = [...todoImages, ...await prepareTodoImages(files, todoImages)];
  } catch (error) {
    todoError = errorText(error);
  } finally {
    pastingTodoImages = false;
    render();
  }
});

app.addEventListener('submit', async event => {
  event.preventDefault();
  const form = event.target as HTMLFormElement;
  if (form.id === 'todo-form' && (savingTodo || pastingTodoImages)) return;
  if (form.id === 'note-form' && savingNote) return;
  if (form.id === 'entry-form' && savingEntry) return;
  if (form.id === 'computer-form' && savingComputer) return;
  if (form.id === 'todo-form') savingTodo = true;
  if (form.id === 'note-form') savingNote = true;
  if (form.id === 'entry-form') savingEntry = true;
  if (form.id === 'computer-form') savingComputer = true;
  const submitButton = form.querySelector<HTMLButtonElement>('button[type=submit]');
  const originalSubmitLabel = submitButton?.textContent ?? '';
  if ((form.id === 'entry-form' || form.id === 'computer-form') && submitButton) {
    submitButton.disabled = true;
    submitButton.textContent = tr("保存中…");
  }
  if (form.id === 'entry-form') { entryError = ''; syncEntryDialog(); }
  try {
    if (await ai.submit(form)) return;
    if (form.id === 'todo-form') {
      const input = form.querySelector<HTMLTextAreaElement>('[name=text]')!;
      todoDraft = input.value;
      if (!todoDraft.trim() && !todoImages.length) throw new Error(tr('请输入待办内容或粘贴图片'));
      if (submitButton) { submitButton.disabled = true; submitButton.textContent = tr("添加中…"); }
      input.readOnly = true;
      form.querySelectorAll<HTMLInputElement | HTMLButtonElement>('[data-remove-todo-image], .todo-tag-actions button, input[name="todo-tag"]').forEach(control => { control.disabled = true; });
      const created = await invoke<Todo>('save_todo_with_images', { id: null, text: todoDraft, images: todoImagePayload(todoImages), tagIds: draftTagIds });
      todoRevision++;
      todos.unshift(created);
      todoDraft = '';
      draftTagIds = [];
      releaseTodoImages(todoImages);
      todoImages = [];
      todoError = '';
      savingTodo = false;
      compactTodoOpen = false;
      render();
      if (mode === 'compact') app.querySelector<HTMLButtonElement>('.compact-foot [data-action="new-todo"]')?.focus();
      else app.querySelector<HTMLTextAreaElement>('#todo-draft-text')?.focus();
      toast(tr(filterTodosByTag([created], activeTodoTag).length ? '已加入待办列表' : '待办已添加，当前筛选未显示此项'));
    } else if (form.id === 'note-form') {
      noteDraft = form.querySelector<HTMLTextAreaElement>('[name=content]')!.value;
      if (!noteDraft.trim()) throw new Error(tr("请输入速记内容"));
      if (submitButton) { submitButton.disabled = true; submitButton.textContent = tr("保存中…"); }
      const saved = await invoke<NoteItem>('save_note', { id: editingNoteId, content: noteDraft });
      noteRevision++;
      notes = [saved, ...notes.filter(item => item.id !== saved.id)];
      noteDraft = ''; noteError = ''; editingNoteId = null; savingNote = false;
      render();
      app.querySelector<HTMLTextAreaElement>('#note-form textarea')?.focus();
      toast(tr("速记已保存"));
    } else if (form.id === 'entry-form' && draft) {
      draft.name = app.querySelector<HTMLInputElement>('#draft-name')!.value;
      draft.target = app.querySelector<HTMLInputElement>('#draft-target')!.value;
      if (draft.kind === 'project') draft.editor = app.querySelector<HTMLInputElement>('#draft-editor')!.value;
      await invoke('save_launcher', { id: draft.id ?? null, computerId: selectedComputerId, kind: draft.kind, name: draft.name, target: draft.target, editor: draft.kind === 'project' ? draft.editor.trim() || null : null });
      draft = null; await refresh(); toast(tr("已保存"));
    } else if (form.id === 'computer-form' && computerDraft) {
      const name = form.querySelector<HTMLInputElement>('#computer-name')!.value.trim();
      if (!name) throw new Error(tr("请输入电脑名称"));
      if (computerDraft.id) {
        await invoke('rename_computer', { id: computerDraft.id, name });
        toast(tr("电脑名称已更新"));
      } else {
        const platform = form.querySelector<HTMLSelectElement>('#computer-platform')!.value as Platform;
        const created = await invoke<Computer>('add_computer', { name, platform });
        selectedComputerId = created.id;
        await saveSetting('selected_computer_id', selectedComputerId);
        toast(tr("电脑档案已添加"));
      }
      computerDraft = null;
      await refresh();
    }
  } catch (error) {
    if (form.id === 'todo-form') { savingTodo = false; todoError = errorText(error); render(); }
    else if (form.id === 'note-form') { savingNote = false; noteError = errorText(error); render(); }
    else if (form.id === 'entry-form') { entryError = errorText(error); syncEntryDialog(); }
    else toast(errorText(error));
  }
  finally {
    if (form.id === 'todo-form') savingTodo = false;
    if (form.id === 'note-form') savingNote = false;
    if (form.id === 'entry-form') { savingEntry = false; syncEntryDialog(); }
    if (form.id === 'computer-form') savingComputer = false;
    if (form.isConnected && submitButton && (form.id === 'entry-form' || form.id === 'computer-form')) {
      submitButton.disabled = false;
      submitButton.textContent = originalSubmitLabel;
    }
  }
});

app.addEventListener('input', event => {
  const input = event.target as HTMLInputElement;
  tools.input(input);
  ai.input(input);
  if (input.id === 'todo-draft-text') {
    todoDraft = input.value;
    todoError = '';
    app.querySelector('#todo-form + .form-error')?.remove();
  }
  if (input.closest('#note-form')) { noteDraft = input.value; noteError = ''; }
  if (input.id === 'entry-search') {
    search = input.value;
    const cursor = input.selectionStart;
    render();
    const replacement = app.querySelector<HTMLInputElement>('#entry-search');
    replacement?.focus(); replacement?.setSelectionRange(cursor, cursor);
  }
  if (draft) {
    if (input.id === 'draft-name') draft.name = input.value;
    if (input.id === 'draft-target') draft.target = input.value;
    if (input.id === 'draft-editor') draft.editor = input.value;
    if (input.closest('#entry-form')) {
      entryError = '';
      const error = app.querySelector<HTMLElement>('.entry-error');
      if (error) { error.textContent = ''; error.hidden = true; }
    }
  }
  if (computerDraft && input.id === 'computer-name') computerDraft.name = input.value;
});

app.addEventListener('change', async event => {
  const input = event.target as HTMLInputElement;
  if (input.id === 'todo-tag-filter') {
    activeTodoTag = input.value === 'all' || input.value === 'untagged' ? input.value : Number(input.value);
    render();
    app.querySelector<HTMLSelectElement>('#todo-tag-filter')?.focus({ preventScroll: true });
    return;
  }
  const todoForm = input.closest<HTMLFormElement>('#todo-form');
  if (todoForm && input.name === 'todo-tag') {
    draftTagIds = readTodoTags(todoForm);
    updateTodoTagSummary(todoForm, draftTagIds);
    return;
  }
  if (input.id === 'todo-date-display' || input.id === 'todo-grouping') {
    if (savingTodoDisplay || reloadingSettings || resettingSettings) return;
    const grouping = input.id === 'todo-grouping';
    savingTodoDisplay = true;
    input.disabled = true;
    try {
      if (grouping) {
        const next = parseTodoGrouping(input.value);
        await saveSetting('todo_grouping', next);
        todoGrouping = next;
      } else {
        const next = parseTodoDateDisplay(input.value);
        await saveSetting('todo_date_display', next);
        todoDateDisplay = next;
      }
    } catch (error) { toast(tr(grouping ? '保存待办时间轴失败：{0}' : '保存待办日期显示失败：{0}', [errorText(error)])); }
    finally {
      savingTodoDisplay = false;
      render();
      app.querySelector<HTMLSelectElement>(`#${input.id}`)?.focus({ preventScroll: true });
    }
    return;
  }
  if (input.id === 'ui-language') {
    if (savingLanguage) return;
    const next = input.value;
    savingLanguage = true; input.disabled = true;
    try {
      await saveSetting('ui_language', next);
      setLocale(next);
      notice = '';
      document.title = tr('桌面小助手');
    } catch (error) { toast(tr('保存语言设置失败：{0}', [errorText(error)])); }
    finally { savingLanguage = false; render(); }
    return;
  }
  tools.input(input);
  ai.input(input);
  try { if (await ai.change(input)) return; }
  catch (error) { toast(errorText(error)); render(); return; }
  if (input.dataset.feature) {
    if (savingVisibility) { render(); return; }
    const feature = input.dataset.feature;
    const next = setFeatureVisible(visibility, feature, input.checked);
    savingVisibility = true;
    app.querySelectorAll<HTMLInputElement>('[data-feature]').forEach(control => { control.disabled = true; });
    try {
      await saveSetting('feature_visibility', JSON.stringify(next));
      visibility = next;
    } catch (error) { toast(tr("保存功能显示失败：{0}", [errorText(error)])); }
    finally {
      savingVisibility = false;
      render();
      app.querySelector<HTMLInputElement>(`[data-feature="${feature}"]`)?.focus({ preventScroll: true });
    }
    return;
  }
  if (input.id === 'computer-platform') {
    if (computerDraft) computerDraft.platform = input.value as Platform;
    return;
  }
  if (input.id !== 'autostart-toggle' && input.id !== 'pin-toggle') return;
  try {
    if (input.id === 'autostart-toggle') {
      if (updatingAutostart) return;
      updatingAutostart = true;
      await saveSetting('autostart', String(input.checked));
      try { if (input.checked) await enable(); else await disable(); }
      catch (error) { await saveSetting('autostart', String(autostart)); throw error; }
      autostart = await isEnabled();
      toast(autostart ? tr("已开启开机启动") : tr("已关闭开机启动"));
    } else if (input.id === 'pin-toggle') await togglePin();
  } catch (error) {
    autostart = await isEnabled().catch(() => autostart);
    toast(errorText(error));
  } finally { updatingAutostart = false; render(); }
});

windowRef.onMoved(({ payload }) => {
  if (pinned || windowFullscreen || changingWindowFullscreen) return;
  clearTimeout(positionTimer);
  positionTimer = window.setTimeout(async () => {
    try {
      await invoke('persist_main_position', { x: payload.x, y: payload.y });
    } catch (error) { console.error(tr("保存窗口位置失败"), error); }
  }, 350);
});

async function centerMainWindow() {
  const monitor = await currentMonitor().catch(() => null) ?? await primaryMonitor();
  if (!monitor) return;
  const size = await windowRef.outerSize();
  await windowRef.setPosition(new PhysicalPosition(
    monitor.workArea.position.x + Math.round((monitor.workArea.size.width - size.width) / 2),
    monitor.workArea.position.y + Math.round((monitor.workArea.size.height - size.height) / 2),
  ));
}

windowRef.onResized(() => {
  clearTimeout(resizeTimer);
  if (changingWindowFullscreen) return;
  if (windowFullscreen) {
    void windowRef.isFullscreen().then(fullscreen => {
      if (!fullscreen && windowFullscreen && !changingWindowFullscreen) { windowFullscreen = false; render(); }
    }).catch(() => {});
    return;
  }
  if (mode !== 'expanded' || applyingMode) return;
  resizeTimer = window.setTimeout(async () => {
    try {
      if (mode !== 'expanded' || applyingMode || windowFullscreen || changingWindowFullscreen) return;
      const [size, scale] = await Promise.all([windowRef.innerSize(), windowRef.scaleFactor()]);
      if (mode !== 'expanded' || applyingMode || windowFullscreen || changingWindowFullscreen) return;
      expandedSize = [Math.round(size.width / scale), Math.round(size.height / scale)];
      localStorage.setItem('expanded_window_size', JSON.stringify(expandedSize));
    } catch (error) { console.error(error); }
  }, 250);
});

async function init() {
  try {
    setLocale(await setting('ui_language'));
    document.title = tr('桌面小助手');
    const [savedMode, savedPage, savedSection, savedWorkbenchSection, savedComputerId, savedPinned, startup, savedVisibility, savedOrder, savedTodoDateDisplay, savedTodoGrouping, version] = await Promise.all([
      setting('mode'), setting('page'), setting('document_section'), setting('workbench_section'), setting('selected_computer_id'), setting('pinned'), isEnabled().catch(() => false), setting('feature_visibility'), setting('feature_order'),
      setting('todo_date_display'), setting('todo_grouping'),
      getVersion().catch(() => ''),
    ]);
    appVersion = version;
    mode = savedMode === 'icon' ? 'icon' : savedMode === 'compact' || savedMode === 'single' ? 'compact' : 'expanded';
    if (savedPage === 'project' || savedPage === 'software') page = 'workbench';
    else page = featureGroups.find(group => group.id === savedPage)?.id ?? (savedPage === 'settings' ? 'settings' : 'document');
    documentSection = savedSection === 'note' ? 'note' : 'todo';
    workbenchSection = savedPage === 'software' ? 'app' : savedPage === 'project' ? 'project' : savedWorkbenchSection === 'app' ? 'app' : 'project';
    selectedComputerId = savedComputerId ?? '';
    pinned = savedPinned === 'true';
    autostart = startup;
    const savedAutostart = await setting('autostart');
    if (savedAutostart !== null && (savedAutostart === 'true') !== autostart) {
      if (savedAutostart === 'true') await enable(); else await disable();
      autostart = await isEnabled();
    }
    visibility = parseVisibility(savedVisibility);
    featureOrder = parseFeatureOrder(savedOrder);
    todoDateDisplay = parseTodoDateDisplay(savedTodoDateDisplay);
    todoGrouping = parseTodoGrouping(savedTodoGrouping);
    normalizeNavigation();
    await applyMode(mode, false);
    if (savedMode === 'single') await saveSetting('mode', 'compact');
    if (savedPage === 'todo') await saveSetting('page', 'document');
    if (savedPage === 'project' || savedPage === 'software') {
      await Promise.all([saveSetting('page', 'workbench'), saveSetting('workbench_section', workbenchSection)]);
    }
    // Center after restoring the mode's size; old drag coordinates must not override startup placement.
    await centerMainWindow();
    try { await windowRef.setAlwaysOnTop(pinned); }
    catch { pinned = false; await saveSetting('pinned', 'false'); toast(tr("当前桌面环境不支持置顶")); }
    await refresh();
    if (selectedComputerId && savedComputerId !== selectedComputerId) await saveSetting('selected_computer_id', selectedComputerId);
    settingsFile = await invoke<SettingsDocument>('read_settings_file');
    settingsRevision = settingsFile.error ? settingsFile.defaults : settingsFile.content;
    render();
    const imported = await invoke<{ error: string | null } | null>('take_database_import_result');
    if (imported) toast(imported.error ? tr('导入失败，当前数据已保留：{0}', [imported.error]) : tr('数据已导入，原数据库已备份'));
  } catch (error) { toast(tr("初始化失败：{0}", [errorText(error)])); }
}

async function reloadFileSettings() {
  if (reloadingSettings) return;
  reloadingSettings = true;
  try {
    settingsFile = await invoke<SettingsDocument>('read_settings_file');
    const effective = settingsFile.error ? settingsFile.defaults : settingsFile.content;
    if (effective !== settingsRevision || settingsDeferred) {
      const [locale, features, pin, startup, order, todoDisplay, grouping] = await Promise.all([setting('ui_language'), setting('feature_visibility'), setting('pinned'), setting('autostart'), setting('feature_order'), setting('todo_date_display'), setting('todo_grouping')]);
      setLocale(locale); document.title = tr('桌面小助手'); visibility = parseVisibility(features); featureOrder = parseFeatureOrder(order); normalizeNavigation();
      todoDateDisplay = parseTodoDateDisplay(todoDisplay);
      todoGrouping = parseTodoGrouping(grouping);
      await invoke('set_tray_recording', { active: tools.recording });
      pinned = pin === 'true'; await windowRef.setAlwaysOnTop(pinned);
      if (startup !== null) {
        const enabled = await isEnabled();
        if ((startup === 'true') !== enabled) { if (startup === 'true') await enable(); else await disable(); }
      }
      autostart = await isEnabled();
      const loaded = await Promise.all([tools.reloadSettings(), ai.reloadSettings()]);
      settingsDeferred = loaded.some(value => !value);
      settingsRevision = effective;
    }
  } finally { reloadingSettings = false; render(); }
}

render();
void listen('assistant-show', async () => {
  try { await applyMode('expanded'); await invoke('restore_main_position', { x: null, y: null }); await windowRef.setFocus(); }
  catch (error) { toast(tr("恢复窗口失败：{0}", [errorText(error)])); }
});
void init();
void listen('assistant-data-changed', () => { void refresh().catch(error => toast(errorText(error))); });
void tools.initialize();
void ai.initialize();
void terminal.initialize();
