import { t } from '../../shared/i18n';
import { tabList, WorkspaceTabs } from '../../shared/workspace-tabs';
import { FolderView } from './folder-view';
import { listLocations, type FileLocations } from './file-api';
import { RecycleBinView } from './recycle-bin';
import { FileLocationPicker } from './location-picker';
import { FileOperations } from './file-operations';
import { directoryKey, FolderFavorites } from './folder-favorites';

export class FileManager {
  private root = document.createElement('div');
  private nav: HTMLElement;
  private content: HTMLElement;
  private tabs = new WorkspaceTabs<FolderView | RecycleBinView>();
  private downloadsId?: number;
  private recycleBinId?: number;
  private operations: FileOperations;
  private locations?: FileLocations;
  private pendingLocations?: Promise<FileLocations>;
  private locationPicker: FileLocationPicker;
  private favorites: FolderFavorites;

  constructor(private readonly notify: (message: string) => void, private readonly openInEditor: (path: string) => Promise<void>) {
    this.favorites = new FolderFavorites(notify);
    this.locationPicker = new FileLocationPicker(() => this.notify(t('无法保存默认打开位置')));
    this.operations = new FileOperations(notify, () => {
      if (this.tabs.active instanceof FolderView) this.tabs.active.updatePaste();
    }, (directory, names) => this.refreshDirectory(directory, names));
    this.root.className = 'workspace-tabbed';
    this.root.innerHTML = '<nav class="workspace-secondary"></nav><div class="workspace-tab-content"></div>';
    this.nav = this.root.querySelector('nav')!;
    this.content = this.root.querySelector('.workspace-tab-content')!;
    this.nav.addEventListener('click', event => {
      const button = (event.target as Element).closest<HTMLButtonElement>('[data-tab-action], [data-files]');
      if (!button) return;
      if (button.dataset.files === 'manage-favorites') {
        this.favorites.manage(() => this.render());
        return;
      }
      if (button.dataset.files === 'visit-favorite' && button.dataset.path) {
        const view = this.tabs.active;
        if (view instanceof FolderView) view.openFavorite(button.dataset.path);
        else this.openDirectory(button.dataset.path);
        return;
      }
      const id = Number(button.dataset.tabId);
      switch (button.dataset.tabAction) {
        case 'downloads':
          if (!this.locations?.downloads) return;
          if (this.downloadsId === undefined) this.downloadsId = this.add(this.locations.downloads);
          else this.tabs.select(this.downloadsId);
          break;
        case 'recycle-bin':
          if (this.recycleBinId === undefined) {
            this.recycleBinId = this.tabs.add(() => new RecycleBinView(this.notify, directory => this.refreshDirectory(directory)));
          }
          else this.tabs.select(this.recycleBinId);
          break;
        case 'add': this.add(this.locationPicker.path, true); break;
        case 'select': this.tabs.select(id); break;
        case 'close':
          this.tabs.close(id);
          if (!this.tabs.active) this.add(this.locationPicker.path, true);
          break;
      }
      this.render();
    });
  }

  mount(host: HTMLElement | null) {
    if (!host) return;
    if (this.root.parentElement !== host) host.replaceChildren(this.root);
    if (!this.tabs.active) this.add(this.locationPicker.path, true);
    this.render();
  }

  openDirectory(path: string) {
    this.add(path);
    this.render();
  }

  private refreshDirectory(directory: string, names?: string[]) {
    const key = directoryKey(directory);
    for (const view of this.tabs.items.values()) {
      if (view instanceof FolderView) view.refreshDirectory(path => directoryKey(path) === key, view === this.tabs.active ? names : undefined);
    }
  }

  private add(path: string | null, preferred = false) {
    return this.tabs.add(() => new FolderView(path, preferred, refresh => this.loadLocations(refresh), this.operations, this.notify,
      () => this.renderTabs(), directory => this.openDirectory(directory), this.openInEditor, this.favorites));
  }

  private loadLocations(refresh = false) {
    if (this.pendingLocations) return this.pendingLocations;
    if (!refresh && this.locations) return Promise.resolve(this.locations);
    this.pendingLocations = listLocations().then(locations => {
      this.locations = locations;
      this.renderTabs();
      return locations;
    }).finally(() => { this.pendingLocations = undefined; });
    return this.pendingLocations;
  }

  private render() {
    this.renderTabs();
    this.tabs.active?.mount(this.content);
  }

  private renderTabs() {
    this.locationPicker.update(this.locations);
    const downloads = this.locations?.downloads;
    // Navigating away turns the Downloads view into a regular, closable folder tab.
    if (this.downloadsId !== undefined) {
      const folder = this.tabs.items.get(this.downloadsId);
      const path = folder instanceof FolderView && folder.location;
      if (!path || !downloads || directoryKey(path) !== directoryKey(downloads)) this.downloadsId = undefined;
    }
    tabList(this.nav, this.tabs, {
      label: t('文件夹标签'), add: t('新建文件夹标签'), icon: 'folder',
      pinned: [
        { action: 'downloads', name: t('下载'), icon: 'download', id: this.downloadsId, disabled: !downloads, title: downloads ?? undefined },
        ...(navigator.userAgent.includes('Windows')
          ? [{ action: 'recycle-bin', name: t('回收站'), icon: 'trash' as const, id: this.recycleBinId }]
          : []),
      ],
      beforeAdd: this.locationPicker.element,
      describe: folder => {
        if (folder instanceof RecycleBinView) return { name: t('回收站') };
        const path = folder.location;
        const separator = navigator.userAgent.includes('Windows') ? /[\\/]/ : '/';
        const name = path?.split(separator).filter(Boolean).at(-1);
        return { name: name || path || t('此电脑'), detail: path ?? undefined };
      },
    });
    const view = this.tabs.active;
    this.favorites.renderSidebar(this.nav, view instanceof FolderView ? view.location : null);
  }
}
