import { escapeHtml as esc, h } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import type { Project } from './editor-api';
import { EditorTree } from './editor-tree';

export type EditorProject = Project & { id: number; expanded: boolean; tree: EditorTree };

export function projectPath(project: EditorProject) {
  if (project.root.startsWith('\\\\?\\UNC\\')) return '\\\\' + project.root.slice(8);
  return project.root.startsWith('\\\\?\\') && project.root[5] === ':' ? project.root.slice(4) : project.root;
}

export class EditorProjects {
  private items = new Map<number, EditorProject>();
  private nextId = 0;
  active: EditorProject | undefined;

  constructor(private readonly changed: () => void) {}

  get(id: number) { return this.items.get(id); }
  contains(project: EditorProject) { return this.items.get(project.id) === project; }

  containing(path: string) {
    const windows = navigator.userAgent.includes('Windows');
    const segments = (value: string) => (windows ? value.replaceAll('\\', '/') : value).split('/').filter(Boolean);
    const same = (left: string, right: string) => windows ? left.toLowerCase() === right.toLowerCase() : left === right;
    const target = segments(path);
    let match: { project: EditorProject; relative: string; prefixLength: number } | undefined;
    for (const project of this.items.values()) {
      const prefix = segments(projectPath(project));
      if (target.length <= prefix.length || (match && match.prefixLength >= prefix.length)) continue;
      if (!prefix.every((part, index) => same(part, target[index]))) continue;
      match = { project, relative: target.slice(prefix.length).join('/'), prefixLength: prefix.length };
    }
    return match;
  }

  open(project: Project) {
    const existing = [...this.items.values()].find(item => item.root === project.root);
    if (existing) {
      this.active = existing;
      existing.expanded = true;
      return existing;
    }
    const id = ++this.nextId;
    const tree = new EditorTree(() => { if (this.items.has(id)) this.changed(); });
    const item = { ...project, id, expanded: true, tree };
    tree.reset(project);
    this.items.set(id, item);
    this.active = item;
    return item;
  }

  close(project: EditorProject) {
    this.items.delete(project.id);
    if (this.active === project) this.active = this.items.values().next().value;
  }

  async refresh() {
    await Promise.all([...this.items.values()].map(project => project.tree.refresh()));
  }

  render(host: HTMLElement, current: { project: EditorProject; path: string } | undefined) {
    const scroll = host.scrollTop;
    const focused = (document.activeElement as HTMLElement | null)?.closest<HTMLButtonElement>('[data-code-action]');
    const projectId = focused && host.contains(focused) ? focused.closest<HTMLElement>('[data-code-project]')?.dataset.codeProject : undefined;
    const action = focused?.dataset.codeAction;
    const path = focused?.dataset.editorPath;
    host.innerHTML = [...this.items.values()].map(project => `
      <div class="code-project" data-code-project="${project.id}">
        <div class="code-project-heading${project === this.active ? ' active' : ''}">
          <button type="button" data-code-action="toggle-project" title="${esc(projectPath(project))}" aria-expanded="${project.expanded}">
            <span aria-hidden="true">${project.expanded ? '▾' : '▸'}</span>${svgIcon('folder')}<b>${esc(project.name)}</b>
          </button>
          <button type="button" class="code-project-close" data-code-action="close-project" title="${h('关闭项目 {0}', [project.name])}" aria-label="${h('关闭项目 {0}', [project.name])}">${svgIcon('close')}</button>
        </div>
        <div class="code-project-tree"${project.expanded ? '' : ' hidden'}></div>
      </div>`).join('');
    for (const project of this.items.values()) {
      if (!project.expanded) continue;
      const tree = host.querySelector<HTMLElement>(`[data-code-project="${project.id}"] .code-project-tree`)!;
      project.tree.render(tree, current?.project === project ? current.path : undefined);
    }
    host.scrollTop = scroll;
    if (projectId && action) {
      const root = host.querySelector(`[data-code-project="${projectId}"]`);
      const entry = path ? root?.querySelector<HTMLButtonElement>(`[data-editor-path="${CSS.escape(path)}"]`)
        : root?.querySelector<HTMLButtonElement>(`[data-code-action="${action}"]`);
      (entry ?? host.querySelector<HTMLButtonElement>('.code-project-heading.active button'))?.focus({ preventScroll: true });
    }
  }
}
