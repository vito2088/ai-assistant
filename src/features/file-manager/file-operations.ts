import { confirm } from '../../shared/app-dialog';
import { t } from '../../shared/i18n';
import { tasks, type TaskProgress } from '../tasks/task-center';
import { archiveEntry, pasteEntry, recycleEntry, renameEntry, type FileEntry } from './file-api';

export type FileAction = 'copy-entry' | 'cut-entry' | 'paste' | 'compress' | 'extract' | 'delete';
export const supportsRecycle = () => navigator.userAgent.includes('Windows');

export class FileOperations {
  private clipboard?: { entries: FileEntry[]; cut: boolean };
  private pasting = false;

  constructor(
    private readonly notify: (message: string) => void,
    private readonly updateControls: () => void,
    private readonly refreshDirectory: (directory: string) => void,
  ) {}

  get canPaste() { return !!this.clipboard?.entries.length && !this.pasting; }

  private async batch(title: string, directory: string, entries: FileEntry[],
    operation: (entry: FileEntry, report: (progress: TaskProgress) => void, index: number) => Promise<void>, visible = false) {
    try {
      await tasks.run(title, directory, async report => {
        const failures: string[] = [];
        for (const [index, entry] of entries.entries()) {
          report({ done: index, total: entries.length, current: entry.name });
          let latest: TaskProgress | undefined;
          try { await operation(entry, progress => { latest = progress; report(progress); }, index); }
          catch (error) { failures.push(`${entry.name} · ${t(String(error))}`); }
          report({ ...latest, done: index + 1, total: entries.length, current: latest?.current || entry.name });
        }
        if (failures.length) throw new Error(t('有 {0} 项处理失败', [failures.length]) + '\n' + failures.join('\n'));
      }, visible);
      this.notify(title + ' · ' + t('已完成'));
    } catch (error) {
      this.notify(t('文件操作失败：{0}', [error instanceof Error ? error.message.split('\n')[0] : String(error)]));
    } finally {
      this.refreshDirectory(directory);
    }
  }

  async rename(directory: string, changes: { entry: FileEntry; name: string }[]) {
    const names = new Map(changes.map(({ entry, name }) => [entry, name]));
    await this.batch(t('重命名'), directory, [...names.keys()],
      async entry => { await renameEntry(directory, entry.name, names.get(entry)!); });
  }

  async run(action: FileAction, directory: string, entries: FileEntry[] = []) {
    if ((action === 'copy-entry' || action === 'cut-entry') && entries.length) {
      const cut = action === 'cut-entry';
      this.clipboard = { entries: [...entries], cut };
      this.updateControls();
      this.notify(t(cut ? '已剪切，选择目标文件夹后粘贴' : '已复制，选择目标文件夹后粘贴'));
    } else if (action === 'paste' && this.canPaste) {
      const clipboard = this.clipboard!;
      const moved = new Set<FileEntry>();
      this.pasting = true;
      this.updateControls();
      try {
        await this.batch(t('粘贴'), directory, clipboard.entries, async entry => {
          await pasteEntry(entry.path, directory, clipboard.cut);
          if (clipboard.cut) moved.add(entry);
        });
      } finally {
        for (const entry of moved) this.refreshDirectory(entry.path.slice(0, -entry.name.length));
        if (clipboard.cut && this.clipboard === clipboard) {
          clipboard.entries = clipboard.entries.filter(entry => !moved.has(entry));
          if (!clipboard.entries.length) this.clipboard = undefined;
        }
        this.pasting = false;
        this.updateControls();
      }
    } else if ((action === 'compress' || action === 'extract') && entries.length) {
      const title = t(action === 'extract' ? '解压 ZIP' : '压缩为 ZIP');
      await this.batch(entries.length === 1 ? title + ' · ' + entries[0].name : title, directory, entries,
        async (item, report, index) => {
          await archiveEntry(item.path, action === 'extract', progress => {
            const done = progress.totalBytes ? progress.bytes : progress.entries;
            const total = progress.totalBytes || progress.totalEntries;
            report({
              done: total ? index + Math.min(1, done / total) : index,
              total: entries.length,
              current: progress.current || item.name,
              detail: t('{0} / {1} 个项目', [progress.entries, progress.totalEntries]),
            });
          });
        }, true);
    } else if (action === 'delete' && entries.length && supportsRecycle()) {
      const names = entries.slice(0, 6).map(entry => entry.name);
      if (entries.length > names.length) names.push(t('另有 {0} 项', [entries.length - names.length]));
      if (!await confirm([directory, ...names].join('\n'), {
        title: t('将选中的 {0} 项移入回收站？', [entries.length]),
        okLabel: t('移入回收站'), destructive: true, focusCancel: true,
      })) return;
      await this.batch(t('移入回收站'), directory, entries, async entry => { await recycleEntry(entry.path); });
    }
  }
}
