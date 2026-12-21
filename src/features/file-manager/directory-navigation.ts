import { getLocale, t } from '../../shared/i18n';
import { listDirectory, listLocations, type Directory, type FileEntry, type FileLocations } from './file-api';

export const COMPUTER = Symbol('computer');
export type DirectoryTarget = string | null | typeof COMPUTER;
export type FileSort = { column: 'name' | 'type' | 'size' | 'modified'; direction: 'ascending' | 'descending' };
export const defaultFileSort: FileSort = { column: 'name', direction: 'ascending' };

export function addressTarget(address: string) {
  const value = address.trim();
  const drive = /^([a-z])(?::[\\/]?)?$/i.exec(value);
  return drive && navigator.userAgent.includes('Windows') ? `${drive[1].toUpperCase()}:\\` : value;
}

// Keep drive roots and UNC shares intact. Each crumb points to a complete absolute path.
export function pathSegments(path: string) {
  const root = /^(?:[a-z]:[\\/]|\\\\[^\\]+\\[^\\]+\\?|\/)/i.exec(path)?.[0];
  if (!root) return path ? [{ label: path, path }] : [];
  const segments = [{ label: root.replace(/\\$/, ''), path: root }];
  const parts = root === '/' ? /[^/]+/g : /[^\\/]+/g;
  for (const match of path.slice(root.length).matchAll(parts)) {
    segments.push({ label: match[0], path: path.slice(0, root.length + match.index! + match[0].length) });
  }
  return segments;
}

export function fileType(entry: FileEntry) {
  if (entry.directory) return t('文件夹');
  const dot = entry.name.lastIndexOf('.');
  return dot > 0 && dot < entry.name.length - 1 ? entry.name.slice(dot + 1).toUpperCase() : t('文件');
}

export function visibleEntries(entries: FileEntry[], filter: string, sort = defaultFileSort) {
  const locale = getLocale();
  const collator = new Intl.Collator(locale, { numeric: true, sensitivity: 'base' });
  const query = filter.trim().toLocaleLowerCase(locale);
  return entries.map((entry, index) => ({ entry, index }))
    .filter(({ entry }) => entry.name.toLocaleLowerCase(locale).includes(query))
    .sort(({ entry: a }, { entry: b }) => {
      if (a.directory !== b.directory) return Number(b.directory) - Number(a.directory);
      const byName = collator.compare(a.name, b.name);
      const direction = sort.direction === 'ascending' ? 1 : -1;
      if (sort.column === 'name') return direction * byName;
      if (sort.column === 'type') return direction * collator.compare(fileType(a), fileType(b)) || byName;
      const left = a[sort.column];
      const right = b[sort.column];
      if (left === null || right === null) return Number(left === null) - Number(right === null) || byName;
      return direction * (left - right) || byName;
    });
}

export class DirectoryNavigation {
  directory: Directory | null = null;
  locations: FileLocations | null = null;
  onComputer = false;
  status = '';
  loading = false;
  revision = 0;

  constructor(
    private readonly changed: (opened: boolean) => void,
    private readonly loadLocations?: (refresh: boolean) => Promise<FileLocations>,
  ) {}

  async open(target: DirectoryTarget, refresh = false) {
    const revision = ++this.revision;
    this.loading = true;
    this.status = t(target === COMPUTER ? '正在读取驱动器…' : '正在读取文件夹…');
    this.changed(false);
    let opened = false;
    try {
      const locationsRequest = this.loadLocations?.(refresh)
        ?? (refresh || !this.locations ? listLocations() : Promise.resolve(this.locations));
      const [directory, locations] = await Promise.all([
        target === COMPUTER ? null : listDirectory(target),
        target === COMPUTER ? locationsRequest : locationsRequest.catch(() => this.locations),
      ]);
      if (revision !== this.revision) return false;
      this.directory = directory;
      this.locations = locations;
      this.onComputer = target === COMPUTER;
      this.status = '';
      opened = true;
      return true;
    } catch (error) {
      if (revision === this.revision) this.status = t(target === COMPUTER ? '无法读取驱动器：{0}' : '无法读取文件夹：{0}', [t(String(error))]);
      return false;
    } finally {
      if (revision === this.revision) {
        this.loading = false;
        this.changed(opened);
      }
    }
  }
}
