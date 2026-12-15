export const featureGroups = [
  { id: 'ai', label: 'AI 协作', children: [{ id: 'aiChat', label: 'AI 聊天与内容助手' }] },
  { id: 'codex', label: 'Codex', children: [{ id: 'codexChats', label: 'Codex 项目与会话' }] },
  { id: 'document', label: '事项与笔记', children: [{ id: 'todo', label: '事项' }, { id: 'note', label: '笔记' }] },
  { id: 'workbench', label: '项目管理', children: [{ id: 'project', label: '项目' }] },
  { id: 'terminal', label: '终端', children: [{ id: 'terminalSessions', label: '本地终端与 SSH' }] },
  { id: 'files', label: '文件管理', children: [{ id: 'localFiles', label: '本机文件' }] },
  { id: 'browser', label: '浏览器', children: [{ id: 'webTabs', label: '网页标签' }] },
  { id: 'editor', label: '代码编辑器', children: [{ id: 'codeWorkspace', label: '本地项目编辑' }] },
  { id: 'tools', label: '应用', children: [{ id: 'screenshot', label: '截图' }, { id: 'recording', label: '录屏' }, { id: 'calculator', label: '计算器' }, { id: 'reminder', label: '提醒' }, { id: 'colorPicker', label: '取色' }, { id: 'screenOff', label: '一键灭屏' }, { id: 'drawing', label: '绘画' }, { id: 'diskCleanup', label: '磁盘管理' }] },
] as const;

export type FeatureGroup = typeof featureGroups[number]['id'];
export type Feature = typeof featureGroups[number]['children'][number]['id'];
export type FeatureVisibility = Record<Feature, boolean>;
export type FeaturePage = FeatureGroup | 'settings';

const isWindows = /\bWindows\b/.test(globalThis.navigator?.userAgent ?? '');
export function isFeatureAvailable(id: Feature): boolean {
  return isWindows || (id !== 'screenOff' && id !== 'diskCleanup');
}

export function parseVisibility(saved: string | null): FeatureVisibility {
  let value: Record<string, unknown> = {};
  try {
    const parsed: unknown = JSON.parse(saved ?? '{}');
    if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) value = parsed as Record<string, unknown>;
  } catch { /* Missing or damaged preferences keep all features available. */ }
  if (typeof value.timer === 'boolean') value.reminder = typeof value.reminder === 'boolean' ? value.reminder || value.timer : value.timer;
  const previousTools = featureGroups.find(group => group.id === 'tools')!.children.filter(child => !['screenOff', 'drawing', 'diskCleanup'].includes(child.id));
  const previousToolsHidden = previousTools.every(child => value[child.id] === false);
  if (typeof value.screenOff !== 'boolean' && previousToolsHidden) value.screenOff = false;
  if (typeof value.drawing !== 'boolean' && previousToolsHidden && (!isWindows || value.screenOff === false)) value.drawing = false;
  if (typeof value.diskCleanup !== 'boolean' && previousToolsHidden && value.screenOff === false && value.drawing === false) value.diskCleanup = false;
  return Object.fromEntries(featureGroups.flatMap(group => group.children.map(child =>
    [child.id, typeof value[child.id] === 'boolean' ? value[child.id] : true],
  ))) as FeatureVisibility;
}

export function groupState(visibility: FeatureVisibility, id: FeatureGroup) {
  const children = featureGroups.find(group => group.id === id)!.children.filter(child => isFeatureAvailable(child.id));
  const count = children.filter(child => visibility[child.id]).length;
  return { checked: count === children.length, partial: count > 0 && count < children.length, visible: count > 0 };
}

export function setFeatureVisible(visibility: FeatureVisibility, id: string, checked: boolean): FeatureVisibility {
  const next = { ...visibility };
  const group = featureGroups.find(group => group.id === id);
  if (group) {
    for (const child of group.children) if (isFeatureAvailable(child.id)) next[child.id] = checked;
  } else if (Object.hasOwn(next, id)) next[id as Feature] = checked;
  return next;
}

export function visiblePages(visibility: FeatureVisibility): FeaturePage[] {
  return [...featureGroups.filter(group => groupState(visibility, group.id).visible).map(group => group.id), 'settings'];
}

export function availablePage(visibility: FeatureVisibility, current: FeaturePage): FeaturePage {
  const pages = visiblePages(visibility);
  return pages.includes(current) ? current : pages[0];
}
