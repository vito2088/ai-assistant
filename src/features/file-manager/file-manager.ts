import { t } from '../../shared/i18n';
import { tabList, WorkspaceTabs } from '../../shared/workspace-tabs';
import { FolderView } from './folder-view';

export class FileManager {
  private root = document.createElement('div');
  private nav: HTMLElement;
  private content: HTMLElement;
  private folders = new WorkspaceTabs<FolderView>();

  constructor(private readonly notify: (message: string) => void) {
    this.root.className = 'workspace-tabbed';
    this.root.innerHTML = '<nav class="workspace-secondary"></nav><div class="workspace-tab-content"></div>';
    this.nav = this.root.querySelector('nav')!;
    this.content = this.root.querySelector('.workspace-tab-content')!;
    this.nav.addEventListener('click', event => {
      const button = (event.target as Element).closest<HTMLButtonElement>('[data-tab-action]');
      if (!button) return;
      const id = Number(button.dataset.tabId);
      switch (button.dataset.tabAction) {
        case 'add': this.add(null); break;
        case 'select': this.folders.select(id); break;
        case 'close':
          this.folders.close(id);
          if (!this.folders.active) this.add(null);
          break;
      }
      this.render();
    });
  }

  mount(host: HTMLElement | null) {
    if (!host) return;
    if (this.root.parentElement !== host) host.replaceChildren(this.root);
    if (!this.folders.active) this.add(null);
    this.render();
  }

  private add(path: string | null) {
    this.folders.add(() => new FolderView(path, this.notify, () => this.renderTabs(), directory => {
      this.add(directory);
      this.render();
    }));
  }

  private render() {
    this.renderTabs();
    this.folders.active?.mount(this.content);
  }

  private renderTabs() {
    tabList(this.nav, this.folders, {
      label: t('文件夹标签'), add: t('新建文件夹标签'), icon: 'folder',
      describe: folder => {
        const path = folder.location;
        const separator = navigator.userAgent.includes('Windows') ? /[\\/]/ : '/';
        const name = path?.split(separator).filter(Boolean).at(-1);
        return { name: name || path || t('用户目录'), detail: path ?? undefined };
      },
    });
  }
}
