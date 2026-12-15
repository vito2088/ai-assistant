import { basename, dirname } from '@tauri-apps/api/path';
import { pickOpen } from '../file-manager/file-picker';
import { getLocale, t } from '../../shared/i18n';
import { createDocument, openFolder, readDocument, saveDocument, type Project } from './editor-api';
import { EditorDocuments } from './editor-documents';
import { EditorProjects, type EditorProject } from './editor-projects';
import { editorLayout, newFileDialog, updateCursor, updateEditorControls } from './editor-view';
import './code-editor.css';

export class CodeEditor {
  private root = document.createElement('div');
  private locale = '';
  private selecting = 0;
  private choosing = false;
  private creating = false;
  private loading = new Map<string, ReturnType<typeof readDocument>>();
  private message = '';
  private documents = new EditorDocuments((doc, dirtyChanged) => {
    if (dirtyChanged) this.renderTabs();
    if (doc !== this.documents.active) return;
    if (dirtyChanged) this.renderControls();
    else updateCursor(this.root, doc);
  });
  private projects = new EditorProjects(() => this.renderTree());

  constructor() {
    this.root.className = 'workspace-tabbed code-workspace';
    this.root.addEventListener('click', event => void this.click(event));
    document.addEventListener('keydown', event => {
      if (!this.root.isConnected || !this.documents.active || document.querySelector('dialog[open]')) return;
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey || event.key.toLowerCase() !== 's') return;
      event.preventDefault();
      void this.save();
    }, true);
  }

  get hasFocus() { return this.documents.hasFocus; }

  mount(host: HTMLElement, restoreFocus: boolean) {
    const languageChanged = getLocale() !== this.locale;
    if (languageChanged) {
      this.locale = getLocale();
      this.root.innerHTML = editorLayout();
      this.root.querySelector('.code-editor-area')!.append(this.documents.host);
    }
    if (this.root.parentElement !== host) host.replaceChildren(this.root);
    this.render();
    this.documents.restore(restoreFocus, languageChanged);
  }

  openProject(workspace: Project) {
    this.selecting++;
    const project = this.projects.open(workspace);
    this.documents.showProject(project);
    this.message = '';
    if (this.root.isConnected) {
      this.render();
      this.root.querySelector('.code-project-heading.active')?.scrollIntoView({ block: 'nearest' });
    }
  }

  async openLocalFile(path: string) {
    const existing = this.projects.containing(path);
    const project = existing?.project ?? this.projects.open(await openFolder(await dirname(path)));
    const relative = existing?.relative ?? await basename(path);
    project.expanded = true;
    await project.tree.reveal(relative);
    await this.openFile(project, relative);
  }

  private async click(event: MouseEvent) {
    const button = (event.target as Element).closest<HTMLButtonElement>('button');
    if (!button) return;
    const id = Number(button.dataset.tabId);
    if (button.dataset.tabAction === 'select') {
      this.selecting++;
      this.documents.select(id);
      this.projects.active = this.documents.active?.project ?? this.projects.active;
      this.setMessage('');
      this.render();
      return;
    }
    if (button.dataset.tabAction === 'close') {
      this.selecting++;
      const before = this.documents.active;
      if (await this.documents.close(id) && this.documents.active !== before) {
        this.projects.active = this.documents.active?.project ?? this.projects.active;
        this.setMessage('');
      }
      this.render();
      return;
    }
    const project = this.projects.get(Number(button.closest<HTMLElement>('[data-code-project]')?.dataset.codeProject));
    switch (button.dataset.codeAction) {
      case 'folder': await this.chooseFolders(); break;
      case 'refresh': await this.projects.refresh(); break;
      case 'new-file': await this.createFile(); break;
      case 'toggle-project':
        if (project) {
          this.projects.active = project;
          project.expanded = !project.expanded;
          this.render();
        }
        break;
      case 'close-project': if (project) await this.closeProject(project); break;
      case 'toggle-folder':
        if (project) {
          this.projects.active = project;
          this.renderControls();
          await project.tree.toggle(button.dataset.editorPath!);
        }
        break;
      case 'open-file': if (project) await this.openFile(project, button.dataset.editorPath!); break;
      case 'save': await this.save(); break;
      case 'reload': await this.reload(); break;
    }
  }

  private async chooseFolders() {
    if (this.choosing) return;
    this.choosing = true;
    this.renderControls();
    try {
      const paths = await pickOpen({ directory: true, multiple: true, purpose: 'editor-projects', title: t('选择项目文件夹') });
      if (!paths?.length) return;
      const results = await Promise.allSettled(paths.map(openFolder));
      for (const result of results) if (result.status === 'fulfilled') this.projects.open(result.value);
      const failure = results.find(result => result.status === 'rejected');
      this.setMessage(failure ? t('无法打开项目文件夹：{0}', [t(String(failure.reason))]) : '');
      this.render();
    } catch (error) {
      this.setMessage(t('无法打开项目文件夹：{0}', [t(String(error))]));
    } finally {
      this.choosing = false;
      this.renderControls();
    }
  }

  private async createFile() {
    const project = this.projects.active;
    if (!project || this.creating) return;
    this.creating = true;
    try {
      const path = await newFileDialog(project, path => createDocument(project.root, path));
      if (!path || !this.projects.contains(project)) return;
      project.expanded = true;
      await project.tree.reveal(path);
      await this.openFile(project, path);
    } finally {
      this.creating = false;
    }
  }

  private async closeProject(project: EditorProject) {
    if (!await this.documents.closeProject(project)) return;
    this.projects.close(project);
    this.projects.active = this.documents.active?.project ?? this.projects.active;
    this.setMessage('');
    this.render();
  }

  private async openFile(project: EditorProject, path: string) {
    if (!this.projects.contains(project)) return;
    const selection = ++this.selecting;
    this.projects.active = project;
    const existing = this.documents.find(project, path);
    if (existing) {
      this.documents.select(existing[0], true);
      this.setMessage('');
      this.render();
      return;
    }
    const key = `${project.id}:${path}`;
    const request = this.loading.get(key) ?? readDocument(project.root, path);
    this.loading.set(key, request);
    this.setMessage(t('正在打开文件…'));
    try {
      const file = await request;
      if (!this.projects.contains(project)) return;
      const activate = selection === this.selecting;
      const opened = this.documents.find(project, path);
      if (!opened) this.documents.open(project, path, file, activate);
      else if (activate) this.documents.select(opened[0], true);
      if (activate) this.setMessage('');
      this.render();
    } catch (error) {
      if (this.projects.contains(project) && selection === this.selecting) this.setMessage(t('无法打开文件：{0}', [t(String(error))]));
    } finally {
      if (this.loading.get(key) === request) this.loading.delete(key);
    }
  }

  private async save() {
    const doc = this.documents.active;
    if (!doc?.dirty || doc.saving) return;
    const snapshot = doc.editor.view.state.doc;
    doc.saving = true;
    this.setMessage('');
    try {
      const version = await saveDocument(doc.project.root, doc.path, snapshot.toString(), doc.file);
      this.documents.didSave(doc, snapshot, version);
      if (this.documents.active === doc && !doc.dirty) this.setMessage(t('文件已保存'));
    } catch (error) {
      this.setMessage(t('无法保存 {0}：{1}', [doc.name, t(String(error))]));
    } finally {
      doc.saving = false;
      this.renderTabs();
      this.renderControls();
    }
  }

  private async reload() {
    const doc = this.documents.active;
    if (!doc || !await this.documents.allowDiscard([doc], t('重新读取“{0}”并丢弃草稿？', [doc.name]))) return;
    const { project } = doc;
    const snapshot = doc.editor.view.state.doc;
    try {
      const file = await readDocument(project.root, doc.path);
      if (!this.projects.contains(project) || doc.saving || this.documents.find(project, doc.path)?.[1] !== doc || doc.editor.view.state.doc !== snapshot) return;
      this.documents.replace(doc, file);
      this.setMessage('');
      this.render();
    } catch (error) {
      if (this.projects.contains(project)) this.setMessage(t('无法打开文件：{0}', [t(String(error))]));
    }
  }

  private render() {
    this.renderTabs();
    this.renderControls();
    this.renderTree();
  }

  private renderTabs() {
    this.documents.renderTabs(this.root.querySelector('.code-tabs')!);
  }

  private renderTree() {
    this.projects.render(this.root.querySelector('.code-tree')!, this.documents.active);
  }

  private setMessage(message: string) {
    this.message = message;
    this.renderControls();
  }

  private renderControls() {
    updateEditorControls(this.root, this.projects.active, this.documents.active, this.choosing, this.message);
  }
}
