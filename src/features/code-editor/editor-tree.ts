import { escapeHtml as esc, getLocale, h } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import { readFolder, type Project, type ProjectEntry } from './editor-api';

type Folder = { entries: ProjectEntry[]; loading?: boolean; error?: string };

export class EditorTree {
  private project: Project | null = null;
  private expanded = new Set<string>();
  private folders = new Map<string, Folder>();

  constructor(private readonly changed: () => void) {}

  reset(project: Project) {
    this.project = project;
    this.expanded.clear();
    this.folders = new Map([['', { entries: project.entries }]]);
  }

  async toggle(path: string) {
    if (this.expanded.delete(path)) {
      this.changed();
      return;
    }
    this.expanded.add(path);
    this.changed();
    if (!this.folders.get(path) || this.folders.get(path)?.error) await this.load(path);
  }

  async refresh() {
    await Promise.all(['', ...this.expanded].map(path => this.load(path)));
  }

  async reveal(path: string) {
    const parents = path.split('/').slice(0, -1);
    let directory = '';
    for (const name of parents) {
      directory = directory ? `${directory}/${name}` : name;
      this.expanded.add(directory);
    }
    await this.refresh();
  }

  render(host: HTMLElement, active: string | undefined) {
    const collator = new Intl.Collator(getLocale(), { sensitivity: 'base', numeric: true });
    const renderFolder = (path: string, depth: number): string => {
      const folder = this.folders.get(path);
      if (folder?.error) return `<div class="code-tree-status" role="status">${h('无法读取文件夹：{0}', [folder.error])}</div>`;
      if (!folder?.entries.length) {
        return `<div class="code-tree-status${folder?.loading || !folder ? ' loading-state' : ''}">${h(folder?.loading || !folder ? '正在读取文件夹…' : '此文件夹为空')}</div>`;
      }
      return folder.entries.slice().sort((a, b) => Number(b.directory) - Number(a.directory) || collator.compare(a.name, b.name))
        .map(entry => {
          const open = this.expanded.has(entry.path);
          const picked = active === entry.path;
          return `<button type="button" class="code-tree-row${picked ? ' selected' : ''}" style="--depth:${depth}" data-code-action="${entry.directory ? 'toggle-folder' : 'open-file'}"
            data-editor-path="${esc(entry.path)}" title="${esc(entry.path)}" ${entry.directory ? `aria-expanded="${open}"` : `aria-current="${picked}"`}>
            <span class="code-tree-caret" aria-hidden="true">${entry.directory ? open ? '▾' : '▸' : ''}</span>${svgIcon(entry.directory ? 'folder' : 'file')}<span class="code-tree-name">${esc(entry.name)}</span>
          </button>${entry.directory && open ? renderFolder(entry.path, depth + 1) : ''}`;
        }).join('');
    };
    host.innerHTML = this.project ? renderFolder('', 0) : '';
  }

  private async load(path: string) {
    const project = this.project;
    if (!project) return;
    const folder: Folder = { entries: this.folders.get(path)?.entries ?? [], loading: true };
    this.folders.set(path, folder);
    this.changed();
    try {
      folder.entries = await readFolder(project.root, path);
    } catch (error) {
      folder.error = String(error);
    } finally {
      folder.loading = false;
      if (this.project === project && this.folders.get(path) === folder) this.changed();
    }
  }
}
