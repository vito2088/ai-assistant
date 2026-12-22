import { t } from '../../shared/i18n';
import type { CodeEditor } from './code-editor';
import type { Project } from './editor-api';

export class EditorPage {
  private instance?: CodeEditor;
  private loading?: Promise<CodeEditor>;
  private host: HTMLElement | null = null;

  get hasFocus() { return this.instance?.hasFocus ?? false; }

  mount(host: HTMLElement | null, restoreFocus: boolean) {
    this.host = host;
    if (!host) return;
    if (this.instance) {
      this.instance.mount(host, restoreFocus);
      return;
    }
    const status = document.createElement('p');
    status.className = 'empty loading-state';
    status.setAttribute('role', 'status');
    status.textContent = t('正在加载编辑器…');
    host.replaceChildren(status);
    void this.load().then(instance => {
      if (this.host === host && host.isConnected) instance.mount(host, false);
    }).catch(error => {
      status.classList.remove('loading-state');
      if (this.host === host) status.textContent = t('无法加载编辑器：{0}', [String(error)]);
    });
  }

  async openProject(project: Project) {
    const instance = await this.load();
    instance.openProject(project);
  }

  async openLocalFile(path: string) {
    const instance = await this.load();
    await instance.openLocalFile(path);
  }

  private load(): Promise<CodeEditor> {
    if (this.instance) return Promise.resolve(this.instance);
    return this.loading ??= import('./code-editor').then(({ CodeEditor }) => {
      this.instance = new CodeEditor();
      return this.instance;
    }).finally(() => { this.loading = undefined; });
  }
}
