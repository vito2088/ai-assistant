import type { Text } from '@codemirror/state';
import { confirm } from '../../shared/app-dialog';
import { t } from '../../shared/i18n';
import { tabList, WorkspaceTabs } from '../../shared/workspace-tabs';
import type { FileContents } from './editor-api';
import { createEditor } from './editor-engine';
import { projectPath, type EditorProject } from './editor-projects';

type Engine = ReturnType<typeof createEditor>;

export type EditorDocument = {
  project: EditorProject;
  path: string;
  name: string;
  file: FileContents;
  surface: HTMLElement;
  editor: Engine;
  saved: Text;
  dirty: boolean;
  saving: boolean;
};

export class EditorDocuments {
  readonly host = document.createElement('div');
  private tabs = new WorkspaceTabs<EditorDocument>();
  private lastProjectTab = new Map<EditorProject, number>();

  constructor(private readonly changed: (doc: EditorDocument, dirtyChanged: boolean) => void) {
    this.host.className = 'code-editor-panes';
    this.host.hidden = true;
  }

  get active() { return this.tabs.active; }
  get hasFocus() { return this.host.contains(document.activeElement); }

  find(project: EditorProject, path: string) {
    return [...this.tabs.items].find(([, doc]) => doc.project === project && doc.path === path);
  }

  open(project: EditorProject, path: string, file: FileContents, activate = true) {
    const previous = this.tabs.activeId;
    const id = this.tabs.add(() => this.makeDocument(project, path, file));
    if (activate) this.select(id, true);
    else if (previous !== null) this.select(previous);
    else this.tabs.activeId = null;
  }

  select(id: number, focus = false) {
    const next = this.tabs.items.get(id);
    if (!next) return;
    this.tabs.select(id);
    this.lastProjectTab.set(next.project, id);
    this.host.hidden = false;
    for (const doc of this.tabs.items.values()) doc.surface.hidden = doc !== next;
    next.editor.view.requestMeasure();
    if (focus) next.editor.view.focus();
  }

  showProject(project: EditorProject) {
    const id = this.lastProjectTab.get(project) ?? [...this.tabs.items].reverse().find(([, doc]) => doc.project === project)?.[0];
    if (id !== undefined) {
      this.select(id);
    } else {
      this.tabs.activeId = null;
      this.host.hidden = true;
    }
  }

  async allowDiscard(entries: EditorDocument[], message: string) {
    if (entries.some(open => open.saving)) return false;
    if (!entries.some(open => open.dirty)) return true;
    return confirm(message, {
      title: t('未保存的修改'), okLabel: t('丢弃修改'), kind: 'warning', destructive: true,
    });
  }

  async close(id: number) {
    const doc = this.tabs.items.get(id);
    if (!doc || !await this.allowDiscard([doc], t('丢弃“{0}”中未保存的修改？', [doc.name]))) return false;
    this.destroy(id, doc);
    this.syncActive();
    return true;
  }

  async closeProject(project: EditorProject) {
    const entries = [...this.tabs.items.values()].filter(doc => doc.project === project);
    if (!await this.allowDiscard(entries, t('丢弃项目“{0}”中未保存的修改？', [project.name]))) return false;
    for (const [id, doc] of this.tabs.items) if (doc.project === project) this.destroy(id, doc);
    this.syncActive();
    return true;
  }

  replace(doc: EditorDocument, contents: FileContents) {
    const entry = this.find(doc.project, doc.path);
    if (!entry || entry[1] !== doc) return;
    const [id] = entry;
    doc.editor.destroy();
    doc.surface.remove();
    this.tabs.items.set(id, this.makeDocument(doc.project, doc.path, contents));
    if (this.tabs.activeId === id) this.select(id, true);
  }

  didSave(doc: EditorDocument, snapshot: Text, version: string) {
    doc.file.version = version;
    doc.saved = snapshot;
    doc.dirty = !doc.editor.view.state.doc.eq(doc.saved);
  }

  restore(focus: boolean, updateLocale: boolean) {
    if (updateLocale) for (const doc of this.tabs.items.values()) doc.editor.updateLocale();
    this.active?.editor.view.requestMeasure();
    if (focus) this.active?.editor.view.focus();
  }

  renderTabs(nav: HTMLElement) {
    const counts = new Map<string, number>();
    for (const doc of this.tabs.items.values()) counts.set(doc.name, (counts.get(doc.name) ?? 0) + 1);
    tabList(nav, this.tabs, {
      label: t('已打开的文件'), icon: 'file',
      describe: doc => ({
        name: (counts.get(doc.name) ?? 0) > 1 ? `${doc.name} · ${doc.project.name}` : doc.name,
        detail: `${projectPath(doc.project)} / ${doc.path}`,
        status: doc.dirty ? t('未保存的修改') : undefined,
      }),
    });
  }

  private syncActive() {
    const id = this.tabs.activeId;
    if (id === null) this.host.hidden = true;
    else this.select(id);
  }

  private makeDocument(project: EditorProject, path: string, file: FileContents) {
    const surface = document.createElement('div');
    surface.className = 'code-editor-pane';
    surface.hidden = true;
    this.host.append(surface);
    const editor = createEditor(surface, path, file.text, update => {
      if (!update.docChanged && !update.selectionSet) return;
      const wasDirty = doc.dirty;
      if (update.docChanged) doc.dirty = !update.state.doc.eq(doc.saved);
      this.changed(doc, wasDirty !== doc.dirty);
    });
    const doc: EditorDocument = {
      project, path, name: path.split('/').at(-1) ?? path, file, surface, editor,
      saved: editor.view.state.doc, dirty: false, saving: false,
    };
    return doc;
  }

  private destroy(id: number, doc: EditorDocument) {
    if (this.lastProjectTab.get(doc.project) === id) this.lastProjectTab.delete(doc.project);
    this.tabs.close(id);
    doc.editor.destroy();
    doc.surface.remove();
  }
}
