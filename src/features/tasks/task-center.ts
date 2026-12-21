import { escapeHtml as esc, h, t } from '../../shared/i18n';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { svgIcon } from '../../shared/icons';
import './task-center.css';

export type TaskProgress = { done: number; total: number; current?: string; detail?: string };
type Task = {
  id: number;
  title: string;
  location: string;
  progress?: TaskProgress;
  start: number;
  end?: number;
  error?: string;
};

class TaskCenter {
  private tasks: Task[] = [];
  private next = 0;
  private dialog?: HTMLDialogElement;
  private expanded?: number;

  button() {
    return `<button type="button" class="icon-button task-center-trigger" data-action="task-center" title="${h('任务中心')}" aria-label="${h('任务中心')}">${svgIcon('tasks')}<span class="task-count" ${this.running ? '' : 'hidden'}>${this.running}</span></button>`;
  }

  private get running() { return this.tasks.filter(task => task.end === undefined).length; }

  async run<T>(title: string, location: string, work: (report: (progress: TaskProgress) => void) => Promise<T>, show = false) {
    const task: Task = { id: ++this.next, title, location, start: Date.now() };
    this.tasks.unshift(task);
    const finished = this.tasks.filter(item => item.end !== undefined);
    if (finished.length > 50) this.tasks = this.tasks.filter(item => item.end === undefined || finished.indexOf(item) < 50);
    this.update();
    if (show) this.open(task.id);
    try {
      return await work(progress => { task.progress = progress; this.update(); });
    } catch (error) {
      task.error = error instanceof Error ? error.message : String(error);
      throw error;
    } finally {
      task.end = Date.now();
      this.update();
    }
  }

  open(id?: number) {
    this.expanded = id;
    if (!this.dialog?.open) {
      const dialog = document.createElement('dialog');
      dialog.className = 'task-center';
      dialog.setAttribute('aria-labelledby', 'task-center-title');
      dialog.innerHTML = `<header><h2 id="task-center-title">${h('任务中心')}</h2><div class="task-actions"><button type="button" data-task-minimize>${h('最小化')}</button><button type="button" data-task-close>${h(this.running ? '后台运行' : '关闭')}</button></div></header>
        <p class="task-summary" role="status"></p><div class="task-list"></div>`;
      dialog.querySelector('[data-task-close]')!.addEventListener('click', () => dialog.close());
      dialog.querySelector('[data-task-minimize]')!.addEventListener('click', () => {
        void getCurrentWindow().minimize().then(() => dialog.close()).catch(error => {
          dialog.querySelector('.task-summary')!.textContent = t(String(error));
        });
      });
      dialog.addEventListener('click', event => {
        const item = (event.target as Element).closest<HTMLButtonElement>('[data-task]');
        if (!item) return;
        this.expanded = this.expanded === Number(item.dataset.task) ? undefined : Number(item.dataset.task);
        this.update();
      });
      dialog.addEventListener('close', () => { dialog.remove(); if (this.dialog === dialog) this.dialog = undefined; }, { once: true });
      document.body.append(dialog);
      this.dialog = dialog;
      dialog.showModal();
    }
    this.update();
  }

  private update() {
    document.querySelectorAll<HTMLElement>('.task-count').forEach(badge => {
      badge.textContent = String(this.running);
      badge.hidden = !this.running;
    });
    const panel = this.dialog;
    if (!panel?.open) return;
    panel.querySelector('.task-summary')!.textContent = t('{0} 项进行中', [this.running]);
    panel.querySelector('[data-task-close]')!.textContent = t(this.running ? '后台运行' : '关闭');
    const list = panel.querySelector<HTMLElement>('.task-list')!;
    const focus = (document.activeElement as HTMLElement | null)?.closest<HTMLElement>('[data-task]')?.dataset.task;
    const scroll = list.scrollTop;
    list.innerHTML = this.tasks.map(task => {
      const active = task.end === undefined;
      const open = task.id === this.expanded;
      const progress = task.progress;
      const percent = progress?.total ? Math.floor(100 * Math.min(progress.done, progress.total) / progress.total) : undefined;
      const status = active ? t('进行中') : t(task.error ? '失败' : '已完成');
      return `<article><button type="button" data-task="${task.id}" aria-expanded="${open}"><strong>${esc(task.title)}</strong><span>${esc(status)}${active && percent !== undefined ? ` · ${Math.min(percent, 99)}%` : ''}</span></button>
        ${active ? `<progress aria-label="${h('任务进度')}" max="100" ${percent === undefined ? '' : `value="${Math.min(percent, 99)}"`}></progress>` : ''}
        ${open ? `<div class="task-detail"><span>${esc(task.location)}</span><time>${esc(new Date(task.start).toLocaleString())}</time>
          ${progress?.current ? `<span>${esc(progress.current)}</span>` : ''}${progress?.detail ? `<span>${esc(progress.detail)}</span>` : ''}
          ${task.error ? `<strong>${esc(task.error)}</strong>` : ''}</div>` : ''}</article>`;
    }).join('') || `<p>${h('暂无任务')}</p>`;
    list.scrollTop = scroll;
    if (focus) list.querySelector<HTMLElement>(`[data-task="${focus}"]`)?.focus({ preventScroll: true });
  }
}

export const tasks = new TaskCenter();
