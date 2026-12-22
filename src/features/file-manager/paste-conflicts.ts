import { escapeHtml as esc, getLocale, h } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import type { PasteConflict, PasteDecision, PastePlan } from './file-api';
import { fileSize } from './file-view';
import './paste-conflicts.css';

const pageSize = 40;
const choices = ['both', 'skip', 'replace'] as const;
const labels = { both: '保留两者', skip: '跳过', replace: '替换' };
const replaceable = ({ incoming, existing }: PasteConflict) => !incoming.directory && !existing.directory;

export async function choosePasteConflicts(directory: string, cut: boolean, plans: PastePlan[]) {
  const decisions = plans.map(plan => plan.conflicts.map<PasteDecision>(conflict => ({ conflict, choice: 'both' })));
  const rows = decisions.flat();
  if (!rows.length) return decisions;
  const dates = new Intl.DateTimeFormat(getLocale(), { dateStyle: 'short', timeStyle: 'medium' });
  const sizes = new Intl.NumberFormat(getLocale(), { maximumFractionDigits: 2 });
  const pages = Math.ceil(rows.length / pageSize);
  const hasMixed = rows.some(row => !replaceable(row.conflict));
  const dialog = document.createElement('dialog');
  dialog.className = 'paste-dialog';
  dialog.setAttribute('aria-labelledby', 'paste-heading');
  dialog.innerHTML = `
    <header><span>${svgIcon('copy')}</span><div>
      <h2 id="paste-heading">${h('有 {0} 个同名项目', [rows.length])}</h2>
      <p title="${esc(directory)}">${h('目标文件夹')} · ${esc(directory)}</p></div>
      <button data-cancel aria-label="${h('关闭')}">${svgIcon('close')}</button></header>
    <div class="paste-notes">
      <p>${h('保留两者会为新项目自动改名。替换会覆盖目标文件。')}</p>
      ${plans.some(plan => plan.merges) ? `<p>${h('同名文件夹会合并，目标中独有的内容会保留。')}</p>` : ''}
      ${hasMixed ? `<p>${h('类型不同的项目不能替换，批量替换时将保留原选择。')}</p>` : ''}
      ${cut ? `<p>${h('跳过的项目将留在原位置。')}</p>` : ''}
    </div>
    <div class="paste-all"><strong>${h('批量处理')}</strong>
      <button data-all="both">${h('全部保留两者')}</button>
      <button data-all="skip">${h('全部跳过')}</button>
      <button data-all="replace" ${rows.some(row => replaceable(row.conflict)) ? '' : 'disabled'}>${h('全部替换')}</button>
    </div>
    <div class="paste-list scroll-area"></div>
    ${pages > 1 ? `<nav><button data-page="-1">${h('上一页')}</button><span></span><button data-page="1">${h('下一页')}</button></nav>` : ''}
    <footer><span aria-live="polite"></span>
      <button data-cancel>${h('取消')}</button><button data-apply></button></footer>`;
  const list = dialog.querySelector<HTMLElement>('.paste-list')!;
  const apply = dialog.querySelector<HTMLButtonElement>('[data-apply]')!;
  let page = 0;
  const version = (item: PasteConflict['incoming']) => item.directory ? h('文件夹')
    : fileSize(item.size, sizes) + (item.modified === null ? '' : ' · ' + dates.format(item.modified));

  function update() {
    const counts = { both: 0, skip: 0, replace: 0 };
    for (const row of rows) counts[row.choice]++;
    dialog.querySelector('footer span')!.innerHTML = choices.map(key => h(labels[key]) + ' ' + counts[key]).join(' · ');
    apply.innerHTML = counts.replace ? h('确认替换并粘贴') : h('确认粘贴');
    apply.classList.toggle('will-replace', counts.replace > 0);
    list.querySelectorAll<HTMLButtonElement>('[data-choice]').forEach(button => {
      button.setAttribute('aria-pressed', String(button.dataset.choice === rows[Number(button.dataset.index)].choice));
    });
  }

  function renderPage() {
    const start = page * pageSize;
    list.innerHTML = rows.slice(start, start + pageSize).map(({ conflict }, i) => `
      <section>
        <strong>${esc(conflict.relative)}</strong>
        <div class="paste-versions">
          <div><b>${h('传入')}</b>${version(conflict.incoming)}</div>
          <div><b>${h('目标已有')}</b>${version(conflict.existing)}</div>
        </div>
        <div class="paste-options" role="group" aria-label="${esc(conflict.relative)}">
          ${choices.map(key => `<button data-index="${start + i}" data-choice="${key}"
            ${key === 'replace' && !replaceable(conflict) ? 'disabled' : ''}>${h(labels[key])}</button>`).join('')}
        </div>
      </section>`).join('');
    list.scrollTop = 0;
    if (pages > 1) {
      dialog.querySelector('nav span')!.textContent = `${page + 1} / ${pages}`;
      dialog.querySelector<HTMLButtonElement>('[data-page="-1"]')!.disabled = page === 0;
      dialog.querySelector<HTMLButtonElement>('[data-page="1"]')!.disabled = page === pages - 1;
    }
    update();
  }

  renderPage();
  return new Promise<PasteDecision[][] | null>(resolve => {
    let confirmed = false;
    dialog.addEventListener('close', () => {
      dialog.remove();
      resolve(confirmed ? decisions : null);
    }, { once: true });
    dialog.addEventListener('keydown', event => event.stopPropagation());
    dialog.addEventListener('click', event => {
      const button = (event.target as Element).closest('button');
      if (!button || button.disabled) return;
      const { choice, index, all, page: delta } = button.dataset;
      if (button === apply || button.hasAttribute('data-cancel')) {
        confirmed = button === apply;
        dialog.close();
      } else if (delta) {
        page += Number(delta);
        renderPage();
      } else if (choice || all) {
        const action = (choice || all) as PasteDecision['choice'];
        for (const row of all ? rows : [rows[Number(index)]]) {
          if (action !== 'replace' || replaceable(row.conflict)) row.choice = action;
        }
        update();
      }
    });
    document.body.append(dialog);
    dialog.showModal();
  });
}
