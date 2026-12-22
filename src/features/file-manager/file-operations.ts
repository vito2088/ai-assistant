import { confirm } from '../../shared/app-dialog';
import { t } from '../../shared/i18n';
import { tasks, type TaskProgress } from '../tasks/task-center';
import { archiveEntry, pasteEntry, previewPaste, recycleEntry, renameEntry, type FileEntry } from './file-api';
import { choosePasteConflicts } from './paste-conflicts';
import { directoryKey } from './folder-favorites';

export type FileAction = 'copy-entry' | 'cut-entry' | 'paste' | 'compress' | 'extract' | 'delete';
export const supportsRecycle = () => navigator.userAgent.includes('Windows');

export class FileOperations {
  private clipboard?: { entries: FileEntry[]; cut: boolean };
  private pasting = false;

  constructor(
    private readonly notify: (message: string) => void,
    private readonly updateControls: () => void,
    private readonly refreshDirectory: (directory: string, names?: string[]) => void,
  ) {}

  get canPaste() { return !!this.clipboard?.entries.length && !this.pasting; }

  get cutPaths() {
    return new Set(this.clipboard?.cut ? this.clipboard.entries.map(entry => entry.path) : []);
  }
  get busy() { return this.pasting; }
  get pasteLabel() {
    if (this.pasting) return t('正在粘贴…');
    return this.clipboard ? t('粘贴 {0} 项', [this.clipboard.entries.length]) : t('粘贴');
  }

  cancelCut() {
    if (!this.clipboard?.cut || this.pasting) return;
    this.clipboard = undefined;
    this.updateControls();
  }

  private async paste(directory: string) {
    const clipboard = this.clipboard!;
    const { entries, cut } = clipboard;
    const moved = new Set<FileEntry>();
    const parents = new Set<string>();
    const names: string[] = [];
    let started = false;
    let written = 0, skipped = 0, replaced = 0, copies = 0;
    const summary = () => [
      t('已写入 {0} 项', [written]),
      copies && t('副本 {0}', [copies]),
      replaced && t('替换 {0}', [replaced]),
      skipped && t('跳过 {0}', [skipped]),
    ].filter(Boolean).join(' · ');
    this.pasting = true;
    this.updateControls();
    try {
      const plans = await previewPaste(entries.map(entry => entry.path), directory);
      const decisions = await choosePasteConflicts(directory, cut, plans);
      if (!decisions) return;
      started = true;
      await tasks.run(t('粘贴'), directory, async report => {
        const failures: string[] = [];
        for (const [index, entry] of entries.entries()) {
          const progress = { total: entries.length, current: entry.name };
          report({ ...progress, done: index, detail: summary() });
          try {
            if (plans[index].error) throw plans[index].error;
            if (cut) parents.add(entry.path.slice(0, -entry.name.length));
            const result = await pasteEntry(entry.path, directory, cut, decisions[index]);
            if (result.name) names.push(result.name);
            written += result.written;
            skipped += result.skipped;
            replaced += result.replaced;
            copies += result.copies;
            if (cut && !result.skipped) moved.add(entry);
          } catch (error) {
            failures.push(`${entry.name} · ${t(String(error))}`);
          }
          report({ ...progress, done: index + 1, detail: summary() });
        }
        if (failures.length) throw new Error([summary() + ' · ' + t('有 {0} 项处理失败', [failures.length]), ...failures].join('\n'));
      });
      const same = cut && [...parents].every(path => directoryKey(path) === directoryKey(directory));
      this.notify(same ? t('项目已在此文件夹中') : summary());
    } catch (error) {
      this.notify(t('文件操作失败：{0}', [error instanceof Error ? error.message.split('\n')[0] : t(String(error))]));
    } finally {
      if (moved.size && this.clipboard === clipboard) {
        clipboard.entries = entries.filter(entry => !moved.has(entry));
        if (!clipboard.entries.length) this.clipboard = undefined;
      }
      this.pasting = false;
      this.updateControls();
      if (started) {
        for (const path of parents) if (directoryKey(path) !== directoryKey(directory)) this.refreshDirectory(path);
        this.refreshDirectory(directory, names);
      }
    }
  }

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
      await this.paste(directory);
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
