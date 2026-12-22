import { t as tr, h, languages, getLocale, setLocale, escapeHtml as esc } from '../shared/i18n';
import { invoke } from '@tauri-apps/api/core';
import { getVersion } from '@tauri-apps/api/app';
import { currentMonitor, primaryMonitor, getCurrentWindow, LogicalSize, PhysicalPosition } from '@tauri-apps/api/window';
import { listen } from '@tauri-apps/api/event';
import { pickOpen, pickSave, quickOpenLocal } from '../features/file-manager/file-picker';
import { openPath, validateSelection, type PickedPath } from '../features/file-manager/file-api';
import { tasks } from '../features/tasks/task-center';
import { AppsWorkspace } from '../features/apps/apps-workspace';
import { confirm as confirmDialog, keepConfirmationOnTop } from '../shared/app-dialog';
import { disable, enable, isEnabled } from '@tauri-apps/plugin-autostart';
import './sidebar.css';
import { SidebarMetrics } from './sidebar-metrics';
import { Tools } from '../features/tools/tools';
import { Ai } from '../features/ai/ai';
import { CodexPanel } from '../features/ai/codex-panel';
import { TerminalWorkspace } from '../features/terminal/terminal';
import { FileManager } from '../features/file-manager/file-manager';
import { BrowserWorkspace } from '../features/browser/browser';
import { EditorPage } from '../features/code-editor/editor-page';
import type { Project as EditorProject } from '../features/code-editor/editor-api';
import { openFolder as openEditorFolder } from '../features/code-editor/editor-api';
import { projectForm, projectManagementPage, type Computer, type ComputerDraft, type Platform, type Project, type ProjectDraft } from '../features/workbench/project-view';
import { openSettingsEditor, type SettingsDocument } from '../features/settings/settings-editor';
import { parseFeatureOrder, orderedGroups, moveFeature, type FeatureOrder } from '../features/settings/feature-order';
import { featureGroups, parseVisibility, groupState, isFeatureAvailable, setFeatureVisible } from '../features/settings/feature-visibility';
import { parseTodoGrouping, type TodoGrouping } from '../features/documents/todo-timeline';
import { parseTodoDateDisplay, todoDateOptions, todoDatePrefix, todoForm, todoPage, compactTodoRows, todoRootDrop, type Todo, type TodoDateDisplay } from '../features/documents/todo-view';
import { installTodoDrag, promotedParent } from '../features/documents/todo-drag';
import { attachMarkdown } from '../features/documents/markdown';
import { openTodoDetails } from '../features/documents/todo-details';
import { openTodoEditor } from '../features/documents/todo-editor';
import { filterTodosByTag, openTodoTagEditor, readTodoTags, todoTagFilter, updateTodoTagSummary, type TodoTag, type TodoTagFilter } from '../features/documents/todo-tags';
import { openTodoImages, pastedImages, prepareTodoImages, releaseTodoImages, todoImagePayload, type TodoImageDraft } from '../features/documents/todo-images';
import { notesPage, type NoteItem } from '../features/documents/notes-view';
import { openNoteDetails, openNoteEditor } from '../features/documents/notes-dialog';
import { robotMark, svgIcon } from '../shared/icons';
import { AboutSettings } from '../features/settings/about';
import { gitHeadLabel, openProjectBranches, type GitHead } from '../features/workbench/project-git';
import { openProjectGitStatus } from '../features/workbench/project-git-status';

import { chooseAction, manageFavorites, readFavorites } from './quick-access';
import './qinghai.css';

type Mode = 'expanded' | 'icon' | 'compact';
type Page = 'document' | 'workbench' | 'terminal' | 'files' | 'browser' | 'editor' | 'tools' | 'ai' | 'codex' | 'settings';
type DocumentSection = 'todo' | 'note';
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

const windowRef = getCurrentWindow();
const app = document.querySelector<HTMLDivElement>('#app')!;
const appView = document.createElement('div');
const sidebarMetrics = new SidebarMetrics();
appView.className = 'app-view';
app.append(appView);
let visibility = parseVisibility(null);
function readDesktopPreference(key: string) {
  try { return localStorage.getItem(key); }
  catch { return null; }
}
function saveDesktopPreference(key: string, value: string) {
  try { localStorage.setItem(key, value); }
  catch { /* Keep the preference for this session. */ }
}
function desktopOrder(raw: string | null) {
  const order = parseFeatureOrder(raw);
  // Promote the assistants in existing layouts until a new order is explicitly saved.
  if (readDesktopPreference('qinghai-sidebar-reordered') !== 'yes') {
    order.groups = ['ai', 'codex', ...order.groups.filter(id => id !== 'ai' && id !== 'codex')];
  }
  return order;
}
let featureOrder = desktopOrder(null);
let reverseProjects = false;
let darkShell = readDesktopPreference('qinghai-appearance') === 'dark';
document.documentElement.classList.toggle('night', darkShell);
let savingFeatureOrder = false;
const orderedFeatures = () => orderedGroups(featureOrder).map(group => ({
  ...group, children: group.children.filter(child => isFeatureAvailable(child.id)),
}));
const orderedPages = (): Page[] => [...orderedFeatures().filter(group=>groupState(visibility,group.id).visible).map(group=>group.id), 'settings'];
let savingVisibility = false;
let mode: Mode = 'expanded';
let page: Page = 'document';
let documentSection: DocumentSection = 'todo';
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
let windowMaximized = false;
let sidebarCollapsed = false;
try { sidebarCollapsed = localStorage.getItem('sidebar_collapsed') === 'true'; }
catch { /* Use the expanded sidebar when storage is unavailable. */ }
let startMaximized = true;
let resumeMaximized = false;
let savingWindowMode = false;
let changingWindowMaximized: Promise<void> | undefined;
let savingTodoDisplay = false;
let notes: NoteItem[] = [];
let noteRevision = 0;
let projects: Project[] = [];
let projectHeads = new Map<string, GitHead>();
let projectHeadsRequest = 0;
const clearTodoDrag = installTodoDrag(app, () => todos, moveTodo);
let movingTodo = false;
let todoDraft = '';
let todoError = '';
let savingTodo = false;
let todoImages: TodoImageDraft[] = [];
let pastingTodoImages = false;
let draftTagIds: number[] = [];
const todoComposer = () => ({ todoDraft, todoError, savingTodo, todoImages, pastingTodoImages, todoTags, draftTagIds });
let compactTodoOpen = false;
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
let draft: ProjectDraft | null = null;
let dialogDraft: ProjectDraft | null = null;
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
}, () => tools.beforeQuit());
const ai = new Ai(() => { if (mode === 'expanded') render(); }, toast, () => { page = 'ai'; render(); void saveSetting('page', page); }, () => notes, refresh);
const codex = new CodexPanel(() => { if (mode === 'expanded' && page === 'codex') render(); }, toast);
const terminal = new TerminalWorkspace(toast, () => { rememberSettingsSection('terminal'); page = 'settings'; render(); void saveSetting('page',page); }, () => { rememberSettingsSection('ai'); page = 'settings'; render(); void saveSetting('page',page); }, () => { if(mode==='expanded'&&page==='settings'&&settingsSection==='terminal')render(); });
const files = new FileManager(toast, async path => openInEditor(await validateSelection(path)));
const appsWorkspace = new AppsWorkspace(render, toast);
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
  if (mode !== 'expanded' || page !== 'workbench') return;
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
  if (changed && mode === 'expanded' && page === 'workbench') render();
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
  const computerId = selectedComputerId;
  const [projectResult] = await Promise.allSettled([
    computerId ? invoke<Project[]>('list_launchers', { kind: 'project', computerId }) : Promise.resolve([]),
  ]);
  if (projectResult.status === 'fulfilled' && computerId === selectedComputerId) projects = projectResult.value;
  render();
  void refreshProjectHeads();
  const failure = [todoResult, noteResult, computersResult, tagsResult, projectResult].find(result => result.status === 'rejected');
  if (failure?.status === 'rejected') throw failure.reason;
}

async function applyMode(next: Mode, startup = false) {
  await changingWindowMaximized?.catch(() => {});
  if (mode === 'expanded' && next !== 'expanded') resumeMaximized = windowMaximized;
  if (windowMaximized) await setWindowMaximized(false);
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
  // Establish the normal window bounds before maximizing so Restore keeps the saved size.
  if (startup) await centerMainWindow();
  if (next === 'expanded' && (startup ? startMaximized : resumeMaximized)) {
    try { await setWindowMaximized(true); }
    catch (error) { toast(tr('切换窗口模式失败：{0}', [errorText(error)])); }
  }
  render();
  void refreshProjectHeads();
}

async function setWindowMaximized(maximized: boolean) {
  if (changingWindowMaximized || windowMaximized === maximized) return;
  clearTimeout(resizeTimer);
  clearTimeout(positionTimer);
  changingWindowMaximized = (maximized ? windowRef.maximize() : windowRef.unmaximize()).then(syncWindowMaximized);
  try {
    await changingWindowMaximized;
  } finally {
    changingWindowMaximized = undefined;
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


function sidebarToggleLabel() {
  return sidebarCollapsed ? tr('展开导航文字') : tr('收起导航文字');
}

function revealPage() {
  appView.querySelector('.sidebar-pages .selected')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}
window.addEventListener('resize', revealPage);

function setSidebarCollapsed(collapsed: boolean) {
  sidebarCollapsed = collapsed;
  try {
    if (collapsed) localStorage.setItem('sidebar_collapsed', 'true');
    else localStorage.removeItem('sidebar_collapsed');
  } catch { /* Keep the preference for this session. */ }
  // Resize the existing workspace without remounting the editor, terminal or forms.
  appView.querySelector('.sidebar')?.classList.toggle('is-collapsed', collapsed);
  const toggle = appView.querySelector<HTMLButtonElement>('.sidebar-toggle');
  if (toggle) {
    toggle.setAttribute('aria-expanded', String(!collapsed));
    toggle.title = sidebarToggleLabel();
    toggle.setAttribute('aria-label', toggle.title);
  }
  revealPage();
  syncSidebarMetrics();
}

function syncSidebarMetrics() {
  const status = appView.querySelector<HTMLElement>('.sidebar-status');
  const show = status && (!sidebarCollapsed || status.matches(':hover, :has(:focus-visible)'));
  sidebarMetrics.mount(show ? status.querySelector('.sidebar-metrics') : null);
}

function topBar() {
  const toggleLabel = esc(sidebarToggleLabel());
  return `<header class="topbar" data-drag>
    <div class="brand-group"><div class="brand"><span class="brand-mark">${robotMark()}${aiBadge()}</span><span>${h("小助手")}</span></div>
      <button type="button" class="icon-button sidebar-toggle" data-action="toggle-sidebar" title="${toggleLabel}" aria-label="${toggleLabel}" aria-controls="main-sidebar" aria-expanded="${!sidebarCollapsed}">${svgIcon('side')}</button>
    </div>
    <div class="workspace-title">
      ${visibility.project ? `<button class="host-picker" data-action="computer-picker" title="${h('电脑列表')}">${svgIcon('computer')}<span>${esc(computers.find(c => c.id === selectedComputerId)?.name || tr('本机'))}</span>${svgIcon('down')}</button>` : ''}
      <button class="quick-trigger" data-action="quick-access" aria-label="${h('快速打开')}">${svgIcon('search')}<span>${h('搜索项目、工具或页面')}</span><kbd>Ctrl K</kbd></button>
    </div>
    <div class="window-actions">
      ${visibility.screenshot ? `<button class="icon-button" data-action="quick-capture" title="${h('截图')}" aria-label="${h('截图')}">${svgIcon('capture')}</button>` : ''}
      ${tasks.button()}
      <button type="button" class="icon-button" data-action="quick-local-file" title="${h('打开本地文件')}" aria-label="${h('打开本地文件')}">${svgIcon('panelFolder')}</button>
      <button class="icon-button ${pinned ? 'active' : ''}" data-action="pin" title="${pinned ? tr("解除固定与置顶") : tr("固定位置并置顶")}" aria-label="${pinned ? tr("解除固定与置顶") : tr("固定位置并置顶")}" aria-pressed="${pinned}">${svgIcon('deskPin')}</button>
      <button class="icon-button" data-action="icon" title="${h("收起为桌面小图标")}" aria-label="${h("收起为桌面小图标")}">${svgIcon('dock')}</button>
      <button class="icon-button" data-action="minimize" title="${h("最小化")}" aria-label="${h("最小化")}">${svgIcon('windowMin')}</button>
      <button type="button" class="icon-button" data-action="window-maximize" title="${h(windowMaximized ? '还原窗口' : '最大化')}" aria-label="${h(windowMaximized ? '还原窗口' : '最大化')}">${svgIcon(windowMaximized ? 'windowRestore' : 'windowMax')}</button>
      <button class="icon-button" data-action="hide-to-tray" title="${h("收起到系统托盘")}" aria-label="${h("收起到系统托盘")}">${svgIcon('windowClose')}</button>
    </div>
  </header>`;
}

async function openInEditor(item: PickedPath) {
  if (!visibility.codeWorkspace) {
    toast(tr('请先在「功能显示」中启用代码编辑器'));
    return;
  }
  if (computerDraft?.name && !await confirmDialog(tr('电脑档案尚未保存，确定离开吗？'))) return;
  if (item.directory) await editor.openProject(await openEditorFolder(item.path));
  page = 'editor';
  search = '';
  draft = null;
  computerDraft = null;
  render();
  await Promise.all([item.directory ? undefined : editor.openLocalFile(item.path), saveSetting('page', page)]);
}

async function openLocalFile() {
  const choice = await quickOpenLocal();
  if (!choice) return;
  const { item, action } = choice;
  const textFile = /(?:\.(?:txt|md|markdown|rs|toml|js|mjs|cjs|jsx|ts|tsx|json|jsonc|html?|css|scss|py|sql|yaml|yml|xml|csv|ini|log|sh|ps1|bat|c|h|cpp|java|go|rb|php|vue|svg)|[\\/](?:README|LICENSE|Dockerfile|Makefile|\.gitignore|\.editorconfig))$/i.test(item.path);
  if (action === 'editor' || (action === 'accept' && !item.directory && visibility.codeWorkspace && textFile)) {
    await openInEditor(item);
  } else if (action === 'system' || !item.directory || !visibility.localFiles) {
    await openPath(item.path);
  } else {
    if (computerDraft?.name && !await confirmDialog(tr('电脑档案尚未保存，确定离开吗？'))) return;
    page = 'files';
    search = '';
    draft = null;
    computerDraft = null;
    files.openDirectory(item.path);
    render();
    await saveSetting('page', page);
  }
}

// Refresh only the calendar at midnight, preserving drafts and selections.
let nextCalendarUpdate: number | undefined;
function syncCalendar() {
  window.clearTimeout(nextCalendarUpdate);
  const calendar = appView.querySelector('.document-date');
  if (!calendar) return;
  const now = new Date();
  const date = new Intl.DateTimeFormat(getLocale(), {
    month: 'long', day: 'numeric', weekday: 'long',
  });
  calendar.textContent = date.formatToParts(now)
    .map(part => part.type === 'weekday' && getLocale() === 'zh-CN' ? `  ·  ${part.value}` : part.value).join('');
  const tomorrow = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
  nextCalendarUpdate = window.setTimeout(syncCalendar, tomorrow.getTime() - now.getTime());
}

function documentPage() {
  return `<div class="document-page"><header class="document-cover"><h1>${h('事项与笔记')}</h1>
    <div class="document-calendar">${svgIcon('calendar')}<span class="document-date"></span></div>
    <nav class="document-tabs" aria-label="${h("事项与笔记切换")}">
    ${orderedFeatures().find(group=>group.id==='document')!.children.filter(child=>visibility[child.id]).map(child=>`<button class="document-tab ${documentSection===child.id?'selected':''}" data-action="document-section" data-section="${child.id}" aria-current="${documentSection===child.id?'page':'false'}">${h(child.label)}</button>`).join('')}
  </nav></header>${documentSection === 'todo'
      ? todoPage(todos, todoComposer(), todoDateDisplay, todoGrouping, savingTodoDisplay || reloadingSettings || resettingSettings, activeTodoTag)
      : notesPage(notes, note => visibility.aiChat ? ai.noteView(note) : '')}</div>`;
}

async function saveNote(id: number | null, content: string) {
  const saved = await invoke<NoteItem>('save_note', { id, content });
  noteRevision++;
  notes = [saved, ...notes.filter(item => item.id !== saved.id)];
  render();
  toast(tr('笔记已保存'));
}

function restoreNoteFocus(action: 'new-note' | 'edit-note' | 'note-details', id?: number) {
  const selector = `[data-action="${action}"]${id === undefined ? '' : `[data-id="${id}"]`}`;
  (app.querySelector<HTMLButtonElement>(selector) ?? app.querySelector<HTMLButtonElement>('[data-action="new-note"]'))?.focus({ preventScroll: true });
}

function editProject(entry: Project, focusEditor = false) {
  entryError = '';
  draft = { id: entry.id, name: entry.name, target: entry.target, editor: entry.editor ?? '' };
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
    dialog.innerHTML = `<header class="entry-dialog-header"><strong id="entry-dialog-title">${h(draft.id ? '编辑{0}' : '添加{0}', [tr('项目')])}</strong><button type="button" class="icon-button" data-action="cancel-entry" title="${h('关闭')}" aria-label="${h('关闭')}">${svgIcon('close')}</button></header>${projectForm(draft)}`;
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
  draft = null; entryError = ''; render();
  app.querySelector<HTMLButtonElement>('[data-action="new-entry"]')?.focus();
}

function featureSettings() {
  const handle = (id: string, label: string) => `<button type="button" class="feature-drag-handle" draggable="${!savingFeatureOrder}" data-order-handle="${id}" title="${h('按住拖动排序，或按 Alt 加上下方向键')}" aria-label="${h('调整顺序')} ${h(label)}">${svgIcon('grip')}</button>`;
  return `<div class="settings-card feature-settings"><div><strong id="feature-settings-title">${h('功能显示')}</strong><p>${h('勾选显示，按住左侧手柄拖动排序；自动保存。')}</p></div>
    <ul class="feature-tree" aria-labelledby="feature-settings-title" aria-busy="${savingFeatureOrder}">${orderedFeatures().map(group => {
      const state = groupState(visibility, group.id);
      return `<li data-order-id="${group.id}" data-order-parent="root"><div class="feature-order-row">${handle(group.id, group.label)}<label class="feature-parent"><input type="checkbox" data-feature="${group.id}" ${state.checked?'checked':''} ${savingVisibility || savingFeatureOrder?'disabled':''}><span>${h(group.label)}</span><small>${group.children.filter(child=>visibility[child.id]).length}/${group.children.length}</small></label></div>
        <ul>${group.children.map(child=>`<li data-order-id="${child.id}" data-order-parent="${group.id}"><div class="feature-order-row">${handle(child.id, child.label)}<label><input type="checkbox" data-feature="${child.id}" ${visibility[child.id]?'checked':''} ${savingVisibility || savingFeatureOrder?'disabled':''}><span>${h(child.label)}</span></label></div></li>`).join('')}</ul></li>`;
    }).join('')}</ul><p class="feature-settings-note">${h('设置始终显示，可随时恢复隐藏的功能。')}</p></div>`;
}

function settingsSectionContent() {
  switch (settingsSection) {
    case 'general': return `<div class="settings-group">
    <div class="settings-card select-settings"><div><strong>${h('界面语言')}</strong><p>${h('选择后立即生效，下次启动会保留')}</p></div><select id="ui-language" aria-label="${h('界面语言')}" ${savingLanguage ? 'disabled' : ''}>${languages.map(language => `<option value="${language.id}" ${language.id === getLocale() ? 'selected' : ''}>${language.name}</option>`).join('')}</select></div>
    <div class="settings-card select-settings"><div><strong>${h('启动窗口模式')}</strong><p>${h('选择后立即生效。标题栏的最大化和还原不影响下次启动。')}</p></div>
      <select id="startup-window-mode" aria-label="${h('启动窗口模式')}" ${savingWindowMode || reloadingSettings || resettingSettings ? 'disabled' : ''}>
        <option value="maximized" ${startMaximized ? 'selected' : ''}>${h('最大化模式')}</option>
        <option value="windowed" ${startMaximized ? '' : 'selected'}>${h('窗口模式')}</option>
      </select></div>
    <div class="settings-card select-settings"><div><strong>${h('事项日期显示')}</strong><p>${h('在事项内容前显示创建日期，可用于主列表和紧凑列表。')}</p></div><select id="todo-date-display" aria-label="${h('事项日期显示')}" ${savingTodoDisplay || reloadingSettings || resettingSettings ? 'disabled' : ''}>${Object.entries(todoDateOptions).map(([value, label]) => `<option value="${value}" ${value === todoDateDisplay ? 'selected' : ''}>${h(label)}</option>`).join('')}</select></div>
    </div>
    <div class="settings-group">
    <div class="settings-card"><div><strong>${h("开机启动")}</strong><p>${h("登录系统后自动打开小助手")}</p></div><label class="switch"><input type="checkbox" id="autostart-toggle" aria-label="${h('开机启动')}" ${autostart ? 'checked' : ''} ${updatingAutostart ? 'disabled' : ''} /><span></span></label></div>
    <div class="settings-card"><div><strong>${h("固定并置顶")}</strong><p>${h("锁定位置，显示在普通窗口上方")}</p></div><label class="switch"><input type="checkbox" id="pin-toggle" aria-label="${h('固定并置顶')}" ${pinned ? 'checked' : ''} /><span></span></label></div>
    <div class="settings-card"><div><strong>${h('显示系统状态栏')}</strong><p>${h('在窗口底部显示 CPU、内存、系统盘占用、可用的温度数据和网速。关闭后停止采样。')}</p></div>
      <label class="switch"><input type="checkbox" id="sidebar-metrics-toggle" aria-label="${h('显示系统状态栏')}" ${sidebarMetrics.visible ? 'checked' : ''} ${resettingSettings ? 'disabled' : ''} /><span></span></label></div>
    </div>
    <div class="settings-note">${h("数据保存在本机。点击右上角 × 收起到系统托盘，小助手继续运行。托盘菜单可显示或退出应用。")}</div>`;
    case 'features': return featureSettings();
    case 'screenshot': case 'recording': return tools.settingsView(settingsSection);
    case 'shortcuts': return tools.shortcutSettingsView();
    case 'ai': return ai.settingsView();
    case 'terminal': return terminal.settingsView();
    case 'advanced': return `<div class="settings-card json-settings-card"><div><strong>${h('设置文件（JSON）')}</strong><p>${h('可直接编辑 settings.json，修正后重新加载即可生效。')}</p>${settingsFile ? `<p class="json-path">${esc(settingsFile.path)}</p>` : ''}</div><div class="json-settings-actions"><button data-action="edit-settings-json">${h('编辑 JSON')}</button><button data-action="open-settings-external">${h('外部编辑器打开')}</button><button data-action="reveal-settings-json">${h('打开文件夹')}</button><button data-action="reload-settings-json" ${reloadingSettings ? 'disabled' : ''}>${h('重新加载')}</button></div></div>
    <div class="settings-card json-settings-card"><div><strong>${h('数据备份与迁移')}</strong><p>${h('事项图片以 PNG 保存在本地 todo-images 文件夹。导出的 ZIP 包含数据库和图片，可直接导入。设置文件和系统凭据另行保存。')}</p></div><div class="json-settings-actions"><button type="button" data-action="export-database" ${transferringDatabase ? 'disabled' : ''}>${h('导出数据')}</button><button type="button" data-action="import-database" ${transferringDatabase ? 'disabled' : ''}>${h('导入数据')}</button><button type="button" data-action="backup-database">${h('立即备份')}</button><button type="button" data-action="open-database-backups">${h('打开备份文件夹')}</button><button type="button" data-action="open-todo-images">${h('打开图片文件夹')}</button></div></div>
    <div class="settings-card reset-settings"><div><strong>${h('恢复默认设置')}</strong><p>${h('恢复窗口、语言、事项日期显示、功能显示和截图录屏偏好，保留业务数据与 AI 配置。')}</p></div><button type="button" class="open-button" data-action="reset-settings" ${resettingSettings ? 'disabled' : ''}>${h('恢复默认')}</button></div>`;
    case 'about': return about.view(appVersion);
  }
}

function settingsPage() {
  return `<div class="settings-layout"><nav class="settings-nav" aria-label="${h('设置分类')}">${settingsSections.map(section => `<button type="button" id="settings-nav-${section.id}" class="settings-nav-button ${settingsSection === section.id ? 'selected' : ''}" data-action="settings-section" data-section="${section.id}" aria-controls="settings-panel" ${settingsSection === section.id ? 'aria-current="page"' : ''}>${h(section.label)}</button>`).join('')}</nav>
    <section class="page-body settings-page" id="settings-panel" aria-labelledby="settings-nav-${settingsSection}">
      <h1 class="settings-title">${h(settingsSections.find(section => section.id === settingsSection)!.label)}</h1>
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
  return `<div class="shell expanded-shell${windowMaximized ? ' window-maximized' : ''}">${topBar()}<div class="workspace-layout">
    <nav id="main-sidebar" class="sidebar${sidebarCollapsed ? ' is-collapsed' : ''}" aria-label="${h('主导航')}">
      <div class="sidebar-pages">${orderedPages().filter(p => p !== 'settings').map(sidebarButton).join('')}</div>
      <div class="sidebar-bottom">${sidebarButton('settings')}<button class="icon-button appearance" data-action="appearance" title="${h('切换外观')}" aria-label="${h('切换外观')}" aria-pressed="${darkShell}">${svgIcon(darkShell ? 'sun' : 'moon')}</button></div>
    </nav>
    <main class="main-content" data-page-content="${page}">${expandedContent()}</main>
    ${sidebarMetrics.visible ? `<div class="sidebar-status">
      <button type="button" class="sidebar-button status-toggle" title="${h('系统状态')}" aria-label="${h('系统状态')}" data-action="toggle-sidebar">${svgIcon('activity')}</button>
      <div class="sidebar-metrics"></div>
    </div>` : ''}
  </div></div>${windowMaximized ? '' : (['North', 'South', 'East', 'West', 'NorthWest', 'NorthEast', 'SouthWest', 'SouthEast'] as const).map(direction => `<div class="window-resize-handle resize-${direction}" data-resize="${direction}" aria-hidden="true"></div>`).join('')}`;
}

function expandedContent() {
  switch (page) {
    case 'document': return documentPage();
    case 'workbench': return projectManagementPage({ computers, selectedComputerId, computerDraft, projects, search, projectHeads, favorites: readFavorites(selectedComputerId), reverse: reverseProjects, terminal: visibility.terminalSessions && computers.some(c => c.isCurrent && c.platform === 'windows') });
    case 'terminal': return terminal.view();
    case 'tools': return appsWorkspace.view(tools.view(), tools.isHome);
    case 'ai': return ai.view();
    case 'codex': return codex.view();
    case 'settings': return settingsPage();
    case 'files':
    case 'browser':
    case 'editor': return '';
  }
}

function pageLabel(p: Page) {
  return p === 'settings' ? tr('设置') : tr(featureGroups.find(group => group.id === p)!.label);
}

function pageIcon(p: Page) {
  const icons: Record<Page, Parameters<typeof svgIcon>[0]> = {
    document: 'document', workbench: 'project', terminal: 'term', files: 'folder', browser: 'globe',
    editor: 'code', tools: 'grid', ai: 'sparkle', codex: 'codex', settings: 'gear',
  };
  return svgIcon(icons[p]);
}

function sidebarButton(p: Page) {
  const label = pageLabel(p);
  const remaining = p === 'document' && visibility.todo ? todos.filter(t => !t.completed).length : 0;
  return `<button type="button" class="sidebar-button ${page === p ? 'selected' : ''}" data-action="page" data-page="${p}" title="${esc(label)}" aria-label="${esc(label)}" ${page === p ? 'aria-current="page"' : ''}>${pageIcon(p)}<span class="sidebar-label">${esc(label)}</span>${remaining ? `<small>${remaining}</small>` : ''}${p === 'tools' ? `<span class="tools-recording-dot recording-dot" ${tools.recording ? '' : 'hidden'} aria-label="${h('正在录屏')}"></span>` : ''}</button>`;
}

function iconView() {
  return `<div class="mini-stage"><button class="mini-orb" data-action="expand" title="${h("点击展开，拖动可移动小图标")}" aria-label="${h("点击展开，拖动可移动小图标")}">${robotMark()}${aiBadge()}</button>
    <div class="orbit-actions">
      <button class="orbit up" data-action="expand" title="${h("展开")}">${svgIcon('expand')}<small>${h("展开")}</small></button>
      ${visibility.todo ? `<button class="orbit right" data-action="new-todo" title="${h("新增事项")}">${svgIcon('add')}<small>${h("新增")}</small></button>` : ''}
      <button class="orbit down ${pinned ? 'on' : ''}" data-action="pin" title="${pinned ? tr("解除固定") : tr("固定")}" aria-pressed="${pinned}">${svgIcon('deskPin')}<small>${h("固定")}</small></button>
      ${visibility.todo ? `<button class="orbit left" data-action="compact" title="${h("紧凑列表")}">${svgIcon('list')}<small>${h("紧凑")}</small></button>` : ''}
    </div>
  </div>`;
}

function compactView() {
  const visibleTodos = filterTodosByTag(todos, activeTodoTag);
  const filtered = activeTodoTag !== 'all';
  const remaining = visibleTodos.filter(t => !t.completed).length;
  const datePrefix = todoDatePrefix(todoDateDisplay);
  return `<div class="shell compact-shell"><header class="compact-head" data-drag><span class="compact-brand"><span class="compact-logo">${robotMark()}${aiBadge()}</span><span>${h("事项")}</span><small>${remaining} ${h("项待完成")}</small></span><div class="window-actions"><button class="icon-button ${pinned ? 'active' : ''}" data-action="pin" title="${pinned ? tr("解除固定与置顶") : tr("固定位置并置顶")}" aria-label="${pinned ? tr("解除固定与置顶") : tr("固定位置并置顶")}" aria-pressed="${pinned}">${svgIcon('deskPin')}</button><button class="icon-button" data-action="icon" title="${h("收起为桌面小图标")}" aria-label="${h("收起为桌面小图标")}">${svgIcon('dock')}</button><button class="icon-button" data-action="hide-to-tray" title="${h("收起到系统托盘")}" aria-label="${h("收起到系统托盘")}">${svgIcon('windowClose')}</button></div>${todoRootDrop()}</header>
    ${todoTagFilter(todoTags, activeTodoTag)}
    <div class="compact-list scroll-area">${visibleTodos.length ? compactTodoRows(visibleTodos, datePrefix, todoTags, todos) : `<div class="compact-empty">${h(filtered ? '没有符合标签筛选的事项' : '还没有事项，点击下方新增')}</div>`}</div>
    <div class="compact-foot"><button data-action="expand">${h("展开主界面")}</button><button data-action="new-todo">${h("＋ 新增")}</button><button data-action="minimize">${h("最小化")}</button></div>
    ${compactTodoOpen ? `<dialog class="compact-todo-dialog" aria-labelledby="compact-todo-title"><div class="compact-dialog-heading"><strong id="compact-todo-title">${h("新增事项")}</strong><button class="icon-button" data-action="cancel-compact-todo" title="${h("关闭")}" aria-label="${h("关闭新增事项")}" ${savingTodo ? 'disabled' : ''}>${svgIcon('close')}</button></div>${todoForm(todoComposer(), false)}</dialog>` : ''}
  </div>`;
}

function normalizeNavigation() {
  if (page !== 'settings' && !groupState(visibility,page).visible) page = orderedFeatures().find(group=>groupState(visibility,group.id).visible)?.id ?? 'settings';
  if (!visibility[documentSection]) documentSection = visibility.todo ? 'todo' : 'note';
  terminal.setAiVisible(visibility.aiChat);
  tools.setVisibleSections(orderedFeatures().find(group => group.id === 'tools')!.children.filter(child => visibility[child.id]).map(child => child.id));
}

const scrollPositions = new Map<string, { top: number; bottom: boolean }>();
const settingsScrollPositions = new Map<SettingsSection, number>();
let renderedSettingsSection = settingsSection;
let renderedPage: Page = page;
function render() {
  clearTodoDrag();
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
  const navigationOffset = app.querySelector('.sidebar-pages')?.scrollTop ?? 0;
  renderedSettingsSection = settingsSection;
  const focusedFeature = document.activeElement instanceof HTMLInputElement ? document.activeElement.dataset.feature : undefined;
  app.querySelectorAll('.toast').forEach(element => element.remove());
  terminal.beforeRender();
  const focusedEditor = editor.hasFocus;
  appView.innerHTML = (mode === 'expanded' ? expanded() : mode === 'compact' ? compactView() : iconView()) + (notice ? `<div class="toast" role="status">${esc(notice)}</div>` : '');
  const todoInput = appView.querySelector<HTMLTextAreaElement>('#todo-draft-text');
  if (todoInput) attachMarkdown(todoInput);
  const status = appView.querySelector('.sidebar-status');
  if (status) {
    for (const type of ['pointerenter', 'pointerleave', 'focusin', 'focusout']) {
      status.addEventListener(type, () => { if (sidebarCollapsed) syncSidebarMetrics(); });
    }
  }
  syncSidebarMetrics();
  files.mount(appView.querySelector('[data-page-content="files"]'));
  browser.mount(appView.querySelector('[data-page-content="browser"]'));
  editor.mount(appView.querySelector('[data-page-content="editor"]'), focusedEditor);
  appsWorkspace.updateBuiltIn();
  const navigation = appView.querySelector<HTMLElement>('.sidebar-pages');
  if (navigation) {
    navigation.scrollTop = navigationOffset;
    revealPage();
  }
  syncCalendar();
  syncEntryDialog();
  if (page === 'settings' && settingsFile?.error) {
    app.querySelectorAll<HTMLInputElement | HTMLButtonElement | HTMLSelectElement | HTMLTextAreaElement>('.settings-page input,.settings-page button,.settings-page select,.settings-page textarea').forEach(control => {
      if (!control.closest('.json-settings-card,.settings-file-notice')) control.disabled = true;
    });
  }
  ai.restoreEditor();
  if (mode === 'expanded' && page === 'codex') codex.mount();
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
  app.querySelectorAll<HTMLElement>('.workbench-page .row-menu[aria-expanded="true"]').forEach(button => { button.setAttribute('aria-expanded', 'false'); });
}

function toggleEntryMenu(button: HTMLElement) {
  const shouldOpen = button.getAttribute('aria-expanded') !== 'true';
  closeEntryMenus();
  if (!shouldOpen) return;
  const id = Number(button.dataset.id);
  const entry = projects.find(item => item.id === id);
  const shell = app.querySelector<HTMLElement>('.shell');
  if (!entry || !shell) return;
  const menu = document.createElement('div');
  menu.className = 'entry-popover project-popover';
  menu.setAttribute('role', 'group');
  menu.setAttribute('aria-label', tr("{0}的操作", [entry.name]));
  const projectActions = `<button data-action="open-configured-editor" data-id="${id}">${entry.editor?.trim() ? h('用外部编辑器打开') : h('配置编辑器')}</button>
    <button data-action="project-git-status" data-id="${id}">${h('Git 管理')}</button>
    <button data-action="open-project-folder" data-id="${id}">${h('打开文件夹')}</button>
    ${visibility.terminalSessions && computers.some(computer => computer.isCurrent && computer.platform === 'windows') ? `<button data-action="open-project-cmd" data-id="${id}">${h('在终端打开 CMD')}</button>` : ''}`;
  menu.innerHTML = `${projectActions}<button data-action="edit-entry" data-id="${id}">${h("编辑")}</button><button class="danger" data-action="remove-entry" data-id="${id}">${h("删除")}</button>`;
  app.append(menu);
  const anchor = button.getBoundingClientRect();
  const bounds = shell.getBoundingClientRect();
  const popup = menu.getBoundingClientRect();
  const left = Math.max(bounds.left + 8, Math.min(anchor.right - popup.width, bounds.right - popup.width - 8));
  const below = anchor.bottom + 6 + popup.height <= bounds.bottom - 8;
  menu.style.left = `${left}px`;
  menu.style.top = `${below ? anchor.bottom + 6 : Math.max(bounds.top + 8, anchor.top - popup.height - 6)}px`;
  button.setAttribute('aria-expanded', 'true');
}

async function transferDatabase(action: 'export' | 'import') {
  if (transferringDatabase) return;
  transferringDatabase = true;
  render();
  try {
    if (action === 'export') {
      const path = await pickSave({
        purpose: 'database-export',
        title: tr('导出数据'),
        filters: [{ name: tr('小助手备份（ZIP）'), extensions: ['zip'] }],
        defaultPath: `desktop-assistant-${Date.now()}.zip`,
      });
      if (path) {
        await tasks.run(tr('导出数据'), path, () => invoke('export_database', { path }));
        toast(tr('数据已导出'));
      }
      return;
    }

    const path = await pickOpen({
      purpose: 'database-import', title: tr('导入数据'),
      filters: [{ name: tr('小助手备份'), extensions: ['zip', 'sqlite3', 'db'] }],
    });
    if (!path) return;
    const preview = await invoke<{ token: string; todos: number; notes: number; images: number }>('preview_database_import', { path });
    const accepted = await confirmDialog(
      tr('备份包含 {0} 个事项、{1} 条笔记和 {2} 张事项图片。下次启动将先备份当前数据库，再用所选备份替换它。确认后应用会退出，请从桌面或开始菜单重新打开。', [preview.todos, preview.notes, preview.images]),
      { title: tr('导入数据'), okLabel: tr('确认导入并退出'), destructive: true },
    );
    if (accepted) await invoke('queue_database_import', { token: preview.token });
    else await invoke('discard_database_import', { token: preview.token });
  } finally {
    transferringDatabase = false;
    render();
  }
}

function dispatchAction(action: string, data: Record<string,string> = {}) {
  const button = document.createElement('button');
  Object.assign(button.dataset, data);
  return runAction(action, button).catch(error => toast(errorText(error)));
}

async function navigateTo(target: Page) {
  if (page !== target) await dispatchAction('page', { page: target });
  return page === target;
}

async function openTool(section: string) {
  if (!await navigateTo('tools')) return;
  await dispatchAction(section === 'screenOff' ? 'tool-screen-off' : 'tool-open', { section });
}

function quickAccess() {
  const pages = orderedPages().map(p => ({
    label: pageLabel(p), icon: pageIcon(p), open: () => void navigateTo(p),
  }));
  const toolsGroup = orderedFeatures().find(group => group.id === 'tools')!;
  const shortcuts = toolsGroup.children.filter(item => visibility[item.id]).map(item => ({
    label: tr(item.label), icon: svgIcon('grid'), detail: tr('应用'), open: () => void openTool(item.id),
  }));
  const entries = projects.filter(p => visibility.project && p.computerId === selectedComputerId).map(project => ({
    label: project.name, detail: project.target, icon: svgIcon('project'),
    open: async () => {
      if (!await navigateTo('workbench')) return;
      if (visibility.codeWorkspace) await dispatchAction('open-project-editor', { id: String(project.id) });
      else { search = project.target; render(); }
    },
  }));
  chooseAction(tr('快速打开'), [...pages, ...entries, ...shortcuts]);
}

async function runAction(action: string, button: HTMLElement) {
  if (action === 'appearance') {
    darkShell = !darkShell;
    document.documentElement.classList.toggle('night', darkShell);
    button.innerHTML = svgIcon(darkShell ? 'sun' : 'moon');
    button.setAttribute('aria-pressed', String(darkShell));
    saveDesktopPreference('qinghai-appearance', darkShell ? 'dark' : 'light');
    return;
  }
  if (action === 'quick-access') { quickAccess(); return; }
  if (action === 'quick-capture') { await openTool('screenshot'); return; }
  if (action === 'computer-picker') {
    const manage = async (name: string) => {
      if (await navigateTo('workbench')) await dispatchAction(name);
    };
    chooseAction(tr('电脑列表'), [
      ...computers.map(c => ({ label: c.name, icon: svgIcon('computer'), detail: c.isCurrent ? tr('本机') : tr('待绑定'),
        open: async () => {
          if (await navigateTo('workbench') && selectedComputerId !== c.id) await dispatchAction('select-computer', { computerId: c.id });
        } })),
      { label: tr('添加电脑'), icon: svgIcon('add'), open: () => manage('new-computer') },
      ...(selectedComputerId ? [{ label: tr('电脑改名'), icon: svgIcon('edit'), open: () => manage('rename-computer') }] : []),
    ], false);
    return;
  }
  if (action === 'manage-favorites') {
    manageFavorites(selectedComputerId, projects.filter(p => p.computerId === selectedComputerId), render);
    return;
  }
  if (action === 'project-sort') { reverseProjects = !reverseProjects; render(); return; }
  if (action === 'toggle-sidebar') {
    setSidebarCollapsed(!sidebarCollapsed);
    return;
  }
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
      if (!await confirmDialog(tr('恢复窗口大小、语言、事项日期显示、功能顺序、置顶、开机启动、快捷键及截图录屏偏好？事项、笔记、项目、应用、提醒、历史记录及 AI 配置会保留。'), { title: tr('恢复默认设置'), kind: 'warning', okLabel: tr('恢复默认') })) return;
      const file = await invoke<SettingsDocument>('read_settings_file');
      const current = JSON.parse(file.content);
      const defaults = JSON.parse(file.defaults);
      defaults.ai_config_v2 = current.ai_config_v2;
      defaults.autostart = false;
      await invoke('save_settings_json', { content: JSON.stringify(defaults, null, 2), expected: file.content });
      expandedSize = [...defaultExpandedSize];
      localStorage.removeItem('expanded_window_size');
      localStorage.removeItem('qinghai-sidebar-reordered');
      localStorage.removeItem('qinghai-appearance');
      darkShell = false;
      document.documentElement.classList.remove('night');
      sidebarMetrics.visible = true;
      setSidebarCollapsed(false);
      rememberSettingsSection('general');
      settingsScrollPositions.clear();
      await reloadFileSettings();
      await applyMode('expanded', true);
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
  if (action === 'download-app-update') {
    await about.downloadUpdate();
    return;
  }
  if (action === 'install-app-update') {
    await about.installUpdate();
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
  if (action.startsWith('aiw-codex-')) {
    if(page==='codex')await codex.action(action,button.dataset.id??'');
    return;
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
    case 'open-todo-images': await invoke('open_todo_images_folder'); break;
    case 'open-database-backups': await invoke('open_database_backups'); break;
    case 'export-database': await transferDatabase('export'); break;
    case 'import-database': await transferDatabase('import'); break;
    case 'reload-settings-json': await reloadFileSettings(); break;
    case 'page':
      if (draft && (draft.name || draft.target || draft.editor) && !await confirmDialog(tr("当前项目尚未保存，确定离开吗？"))) break;
      if (computerDraft?.name && !await confirmDialog(tr("电脑档案尚未保存，确定离开吗？"))) break;
      page = button.dataset.page as Page;
      if (page === 'tools') tools.showHome();
      search = '';
      draft = null;
      computerDraft = null;
      render();
      void refreshProjectHeads();
      await saveSetting('page', page);
      if (page === 'settings') await reloadFileSettings();
      break;
    case 'document-section':
      documentSection = button.dataset.section as DocumentSection;
      render();
      await saveSetting('document_section', documentSection);
      break;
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
    case 'quick-local-file': await openLocalFile(); break;
    case 'task-center': tasks.open(); break;
    case 'apps-built-in': await appsWorkspace.select('built-in'); break;
    case 'apps-system': await appsWorkspace.select('system'); break;
    case 'apps-refresh': await appsWorkspace.refresh(); break;
    case 'apps-launch': await appsWorkspace.action('open', button.dataset.appId); break;
    case 'apps-uninstall': await appsWorkspace.action('uninstall', button.dataset.appId); break;
    case 'apps-settings': await appsWorkspace.action('settings'); break;
    case 'icon': await applyMode('icon'); break;
    case 'compact': await applyMode('compact'); break;
    case 'window-maximize':
      if (applyingMode || changingWindowMaximized) break;
      button.setAttribute('disabled', '');
      try { await setWindowMaximized(!windowMaximized); }
      finally {
        render();
        app.querySelector<HTMLButtonElement>('[data-action="window-maximize"]')?.focus({ preventScroll: true });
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
    case 'new-note':
      openNoteEditor(null, saveNote, () => restoreNoteFocus('new-note'));
      break;
    case 'edit-note':
    case 'note-details': {
      const note = notes.find(item => item.id === id);
      if (!note) break;
      if (action === 'note-details') openNoteDetails(note, () => restoreNoteFocus('note-details', id));
      else openNoteEditor(note, saveNote, () => restoreNoteFocus('edit-note', id));
      break;
    }
    case 'delete-note': {
      const note = notes.find(item => item.id === id);
      if (!note || !await confirmDialog(tr("删除这条笔记？"), { title: tr("删除笔记"), kind: 'warning', okLabel: tr("删除"), destructive: true })) break;
      await invoke('delete_note', { id });
      noteRevision++;
      notes = notes.filter(item => item.id !== id);
      render(); toast(tr("笔记已删除")); break;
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
    case 'promote-todo': {
      const parent = promotedParent(todos, id);
      if (parent !== undefined) await moveTodo(id, parent);
      break;
    }
    case 'add-subtodo': {
      const parent = todos.find(item => item.id === id);
      if (!parent) break;
      openTodoEditor(app, parent, saved => {
        todoRevision++;
        todos.unshift(saved);
        render();
        revealTodo(saved.id);
        toast(tr(filterTodosByTag([saved], activeTodoTag).length ? '已添加子事项' : '事项已添加，当前筛选未显示此项'));
      }, todoTags, 'child');
      break;
    }
    case 'edit-todo': {
      const todo = todos.find(item => item.id === id);
      if (todo) openTodoEditor(app, todo, saved => {
        todoRevision++;
        todos = todos.map(item => item.id === saved.id ? saved : item);
        render();
        toast(tr('事项已更新'));
      }, todoTags);
      break;
    }
    case 'todo-details': {
      const todo = todos.find(item => item.id === id);
      if (todo) openTodoDetails(app, todo, todoTags);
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
      if (!todo || !await confirmDialog(tr("删除事项“{0}”？", [todo.text || tr('图片事项')]), { title: tr("删除事项"), kind: 'warning', okLabel: tr("删除"), destructive: true })) break;
      await invoke('delete_todo', { id });
      todoRevision++;
      todos = todos.filter(item => item.id !== id).map(item => item.parentId === id ? { ...item, parentId: todo.parentId } : item);
      render(); toast(tr("事项已删除")); break;
    }
    case 'new-entry':
      if (savingEntry || pickingEntry) break;
      entryError = ''; draft = { name: '', target: '', editor: '' }; render(); break;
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
        if (page !== 'workbench' || mode !== 'expanded' || selectedComputerId !== project.computerId) break;
        project.lastOpenedAt = Date.now();
        projects = [project, ...projects.filter(p => p !== project)];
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
        editProject(project, true);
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
      const entry = projects.find(x => x.id === id);
      if (entry) editProject(entry);
      break;
    }
    case 'cancel-entry': closeEntryDialog(); break;
    case 'pick-target':
    case 'pick-editor': {
      if (!draft || savingEntry || pickingEntry) break;
      const activeDraft = draft;
      const directory = action === 'pick-target';
      pickingEntry = true; syncEntryDialog();
      try {
        const selected = await pickOpen({ purpose: directory ? 'workbench-project' : 'workbench-program', directory, title: directory ? tr("选择项目文件夹") : tr("选择外部编辑器") });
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
      if (draft?.id && await confirmDialog(tr("从小助手移除“{0}”？磁盘文件不会删除。", [draft.name]), { title: tr("移除项目"), kind: 'warning', okLabel: tr("移除"), destructive: true })) {
        await invoke('delete_launcher', { id: draft.id }); draft = null; await refresh(); toast(tr("项目已移除"));
      }
      break;
    case 'remove-entry': {
      const entry = projects.find(item => item.id === id);
      if (!entry || !await confirmDialog(tr("从小助手移除“{0}”？磁盘文件不会删除。", [entry.name]), { title: tr("移除项目"), kind: 'warning', okLabel: tr("移除"), destructive: true })) break;
      await invoke('delete_launcher', { id });
      if (draft?.id === id) draft = null;
      await refresh(); toast(tr("项目已移除")); break;
    }
  }
}

async function persistFeatureOrder(next: FeatureOrder) {
  if (savingFeatureOrder || savingVisibility || settingsFile?.error || JSON.stringify(next)===JSON.stringify(featureOrder)) return;
  savingFeatureOrder=true;
  app.querySelectorAll<HTMLInputElement>('[data-feature]').forEach(input=>input.disabled=true);
  try {
    await saveSetting('feature_order', JSON.stringify(next));
    featureOrder = next;
    saveDesktopPreference('qinghai-sidebar-reordered', 'yes');
  }
  catch (error) { toast(tr('保存排序失败：{0}',[errorText(error)])); }
  finally { savingFeatureOrder=false; render(); }
}
let featureDrag: { id: string; parent: string } | null = null;
function revealTodo(id: number) {
  app.querySelector<HTMLElement>(`[data-todo-drop="${id}"]`)?.scrollIntoView({ block: 'nearest' });
}

async function moveTodo(id: number, parentId: number | null) {
  const item = todos.find(todo => todo.id === id);
  if (!item || movingTodo || (item.parentId ?? null) === parentId) return;
  movingTodo = true;
  try {
    await invoke('move_todo', { id, parentId });
    todoRevision++;
    todos = todos.map(todo => todo.id === id ? { ...todo, parentId } : todo);
    render();
    revealTodo(id);
    app.querySelector<HTMLElement>(`[data-todo-drag="${id}"]`)?.focus({ preventScroll: true });
  } catch (error) { toast(tr(errorText(error))); }
  finally { movingTodo = false; }
}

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
  const previewImage = (event.target as HTMLElement).closest<HTMLButtonElement>('#todo-form [data-preview-image]');
  if (previewImage) {
    openTodoImages(app, 0, todoImages, Number(previewImage.dataset.previewImage));
    return;
  }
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
  if (mode === 'expanded' && !event.defaultPrevented && !event.isComposing && !event.shiftKey && !event.altKey
    && (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k' && !document.querySelector('dialog[open]')
    && !(event.target as HTMLElement)?.closest?.('textarea,input,[contenteditable=true],.xterm,.cm-editor')) {
    event.preventDefault();
    quickAccess();
    return;
  }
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
  if (pinned || windowMaximized || changingWindowMaximized || event.button !== 0) return;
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
  if (form.id === 'entry-form' && savingEntry) return;
  if (form.id === 'computer-form' && savingComputer) return;
  if (form.id === 'todo-form') savingTodo = true;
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
      if (!todoDraft.trim() && !todoImages.length) throw new Error(tr('请输入事项内容或粘贴图片'));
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
      toast(tr(filterTodosByTag([created], activeTodoTag).length ? '已加入事项列表' : '事项已添加，当前筛选未显示此项'));
    } else if (form.id === 'entry-form' && draft) {
      draft.name = app.querySelector<HTMLInputElement>('#draft-name')!.value;
      draft.target = app.querySelector<HTMLInputElement>('#draft-target')!.value;
      draft.editor = app.querySelector<HTMLInputElement>('#draft-editor')!.value;
      await invoke('save_launcher', { id: draft.id ?? null, computerId: selectedComputerId, kind: 'project', name: draft.name, target: draft.target, editor: draft.editor.trim() || null });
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
    else if (form.id === 'entry-form') { entryError = errorText(error); syncEntryDialog(); }
    else toast(errorText(error));
  }
  finally {
    if (form.id === 'todo-form') savingTodo = false;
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
  if (input.id === 'apps-search') appsWorkspace.filterBy(input.value);
  ai.input(input);
  if (input.id === 'todo-draft-text') {
    todoDraft = input.value;
    todoError = '';
    app.querySelector('#todo-form + .form-error')?.remove();
  }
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
  if (input.id === 'sidebar-metrics-toggle') {
    sidebarMetrics.visible = input.checked;
    render();
    app.querySelector<HTMLInputElement>('#sidebar-metrics-toggle')?.focus({ preventScroll: true });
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
    } catch (error) { toast(tr(grouping ? '保存事项时间轴失败：{0}' : '保存事项日期显示失败：{0}', [errorText(error)])); }
    finally {
      savingTodoDisplay = false;
      render();
      app.querySelector<HTMLSelectElement>(`#${input.id}`)?.focus({ preventScroll: true });
    }
    return;
  }
  if (input.id === 'startup-window-mode') {
    if (savingWindowMode || reloadingSettings || resettingSettings) return;
    const maximized = input.value === 'maximized';
    savingWindowMode = true;
    input.disabled = true;
    try {
      await saveSetting('start_maximized', String(maximized));
      startMaximized = maximized;
      await changingWindowMaximized;
      if (mode === 'expanded' && !applyingMode) await setWindowMaximized(maximized);
    } catch (error) { toast(tr('切换窗口模式失败：{0}', [errorText(error)])); }
    finally {
      savingWindowMode = false;
      render();
      app.querySelector<HTMLSelectElement>('#startup-window-mode')?.focus({ preventScroll: true });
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
  if (pinned || windowMaximized || changingWindowMaximized) return;
  clearTimeout(positionTimer);
  positionTimer = window.setTimeout(async () => {
    try {
      if (applyingMode || changingWindowMaximized || await windowRef.isMaximized()) return;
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

async function syncWindowMaximized() {
  const maximized = await windowRef.isMaximized();
  if (windowMaximized !== maximized) {
    windowMaximized = maximized;
    render();
  }
}

windowRef.onResized(() => {
  clearTimeout(resizeTimer);
  if (changingWindowMaximized || mode !== 'expanded' || applyingMode) return;
  void syncWindowMaximized().catch(() => {});
  resizeTimer = window.setTimeout(async () => {
    try {
      const [maximized, minimized, size, scale] = await Promise.all([
        windowRef.isMaximized(), windowRef.isMinimized(), windowRef.innerSize(), windowRef.scaleFactor(),
      ]);
      if (mode !== 'expanded' || applyingMode || maximized || minimized || changingWindowMaximized) return;
      expandedSize = [Math.round(size.width / scale), Math.round(size.height / scale)];
      localStorage.setItem('expanded_window_size', JSON.stringify(expandedSize));
    } catch (error) { console.error(error); }
  }, 250);
});

async function init() {
  let shown = false;
  try {
    setLocale(await setting('ui_language'));
    document.title = tr('桌面小助手');
    const [savedMaximized, savedPage, savedSection, savedComputerId, savedPinned, startup, savedVisibility, savedOrder, savedTodoDateDisplay, savedTodoGrouping, version] = await Promise.all([
      setting('start_maximized'), setting('page'), setting('document_section'), setting('selected_computer_id'), setting('pinned'), isEnabled().catch(() => false), setting('feature_visibility'), setting('feature_order'),
      setting('todo_date_display'), setting('todo_grouping'),
      getVersion().catch(() => ''),
    ]);
    appVersion = version;
    startMaximized = savedMaximized !== 'false';
    if (savedPage === 'project' || savedPage === 'software') page = 'workbench';
    else page = featureGroups.find(group => group.id === savedPage)?.id ?? (savedPage === 'settings' ? 'settings' : 'document');
    documentSection = savedSection === 'note' ? 'note' : 'todo';
    selectedComputerId = savedComputerId ?? '';
    pinned = savedPinned === 'true';
    autostart = startup;
    visibility = parseVisibility(savedVisibility);
    featureOrder = desktopOrder(savedOrder);
    todoDateDisplay = parseTodoDateDisplay(savedTodoDateDisplay);
    todoGrouping = parseTodoGrouping(savedTodoGrouping);
    normalizeNavigation();
    await applyMode('expanded', true);
    await windowRef.show();
    shown = true;
    const savedAutostart = await setting('autostart');
    if (savedAutostart !== null && (savedAutostart === 'true') !== autostart) {
      if (savedAutostart === 'true') await enable(); else await disable();
      autostart = await isEnabled();
    }
    if (savedPage === 'todo') await saveSetting('page', 'document');
    if (savedPage === 'project' || savedPage === 'software') await saveSetting('page', 'workbench');
    try { await windowRef.setAlwaysOnTop(pinned); }
    catch { pinned = false; await saveSetting('pinned', 'false'); toast(tr("当前桌面环境不支持置顶")); }
    await refresh();
    if (selectedComputerId && savedComputerId !== selectedComputerId) await saveSetting('selected_computer_id', selectedComputerId);
    settingsFile = await invoke<SettingsDocument>('read_settings_file');
    settingsRevision = settingsFile.error ? settingsFile.defaults : settingsFile.content;
    render();
    const imported = await invoke<{ error: string | null } | null>('take_database_import_result');
    if (imported) toast(imported.error ? tr('导入失败，当前数据已保留：{0}', [imported.error]) : tr('数据已导入，原数据库已备份'));
    const updated = await invoke<boolean | null>('take_update_result').catch(() => null);
    if (updated !== null) toast(updated ? tr('已成功更新至 v{0}', [appVersion]) : tr('更新未完成，请重新检查更新。'));
  } catch (error) {
    if (!shown) await windowRef.show();
    toast(tr("初始化失败：{0}", [errorText(error)]));
  }
}

async function reloadFileSettings() {
  if (reloadingSettings) return;
  reloadingSettings = true;
  try {
    settingsFile = await invoke<SettingsDocument>('read_settings_file');
    const effective = settingsFile.error ? settingsFile.defaults : settingsFile.content;
    if (effective !== settingsRevision || settingsDeferred || resettingSettings) {
      const [locale, features, pin, startup, order, todoDisplay, grouping, maximized] = await Promise.all([setting('ui_language'), setting('feature_visibility'), setting('pinned'), setting('autostart'), setting('feature_order'), setting('todo_date_display'), setting('todo_grouping'), setting('start_maximized')]);
      if (startMaximized !== (maximized !== 'false')) {
        startMaximized = maximized !== 'false';
        if (!resettingSettings && mode === 'expanded') await setWindowMaximized(startMaximized);
      }
      setLocale(locale); document.title = tr('桌面小助手'); visibility = parseVisibility(features); featureOrder = desktopOrder(order); normalizeNavigation();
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
  try {
    if (mode !== 'expanded') await applyMode('expanded');
    if (!windowMaximized) await invoke('restore_main_position', { x: null, y: null });
    await windowRef.setFocus();
  }
  catch (error) { toast(tr("恢复窗口失败：{0}", [errorText(error)])); }
});
void init();
void listen('assistant-data-changed', () => { void refresh().catch(error => toast(errorText(error))); });
void tools.initialize();
void ai.initialize();
void terminal.initialize();
