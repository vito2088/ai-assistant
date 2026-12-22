import MarkdownIt from 'markdown-it';
import { h, t } from '../../shared/i18n';
import './markdown.css';

const md = new MarkdownIt({ html: false, breaks: true });
md.validateLink = url => /^https?:\/\/[^\s]+$/i.test(url);
md.renderer.rules.link_open = (tokens, index, options, _env, renderer) => {
  tokens[index].attrSet('target', '_blank');
  tokens[index].attrSet('rel', 'noopener noreferrer');
  return renderer.renderToken(tokens, index, options);
};
// A saved note should never contact a remote image host while rendering.
md.renderer.rules.image = (tokens, index) => md.utils.escapeHtml(tokens[index].content);

export function markdown(text: string) {
  return md.render(text).trim();
}

export function markdownSummary(text: string) {
  if (!/[`*_[#~>\n]|^[-+]\s/.test(text)) return text;
  return md.parse(text, {}).map(token => token.children
    ? token.children.map(part => part.type.endsWith('break') ? '\n' : part.content).join('')
    : token.content).filter(Boolean).join('\n').trim() || text;
}

const formats = [
  ['标题', 'H₂', '## ', ''],
  ['加粗', '<b>B</b>', '**', '**', 'b'],
  ['斜体', '<i>I</i>', '*', '*', 'i'],
  ['无序列表', '☷', '- ', ''],
  ['引用', '❝', '> ', ''],
  ['代码', '&lt;/&gt;', '`', '`', 'e'],
] as const;

export function attachMarkdown(input: HTMLTextAreaElement) {
  const bar = document.createElement('div');
  bar.className = 'md-tools';
  bar.setAttribute('role', 'group');
  bar.setAttribute('aria-label', 'Markdown');
  bar.innerHTML = formats.map(([label, icon,,, key], index) => {
    const name = h(label) + (key ? ` · Ctrl+${key.toUpperCase()}` : '');
    return `<button type="button" data-format="${index}" title="${name}" aria-label="${name}">${icon}</button>`;
  }).join('') + `<small></small><button type="button" data-preview aria-pressed="false">${h('预览')}</button>`;
  const preview = document.createElement('div');
  preview.className = 'md-body md-preview';
  preview.hidden = true;
  preview.tabIndex = 0;
  const toggle = bar.querySelector<HTMLButtonElement>('[data-preview]')!;
  const buttons = bar.querySelectorAll<HTMLButtonElement>('[data-format]');
  input.before(bar);
  input.after(preview);
  const counter = bar.querySelector('small')!;
  const refresh = () => {
    counter.textContent = `${input.value.length} / ${input.maxLength}`;
    counter.hidden = input.value.length < input.maxLength * .75;
    if (!preview.hidden) preview.innerHTML = markdown(input.value) || h('暂无内容');
  };
  const setPreview = (on: boolean) => {
    input.hidden = on;
    preview.hidden = !on;
    buttons.forEach(button => { button.disabled = on; });
    toggle.setAttribute('aria-pressed', String(on));
    toggle.textContent = t(on ? '编辑' : '预览');
    refresh();
    (on ? preview : input).focus({ preventScroll: true });
  };
  toggle.addEventListener('click', () => setPreview(preview.hidden));
  refresh();
  input.addEventListener('input', refresh);
  const replace = (start: number, end: number, value: string, offset = value.length, length = 0) => {
    if (input.readOnly) return;
    if (input.value.length + value.length - (end - start) > input.maxLength) {
      counter.hidden = false;
      return;
    }
    input.focus();
    input.setSelectionRange(start, end);
    // WebView2 records insertText in the same undo history as normal typing.
    if (!document.execCommand?.('insertText', false, value)) {
      input.setRangeText(value, start, end, 'end');
      input.dispatchEvent(new Event('input', { bubbles: true }));
    }
    input.setSelectionRange(start + offset, start + offset + length);
  };
  const format = (index: number) => {
    const [,, prefix, suffix] = formats[index];
    const { selectionStart: start, selectionEnd: end, value } = input;
    if (!suffix) {
      const from = value.slice(0, start).lastIndexOf('\n') + 1;
      const lines = value.slice(from, end).split('\n');
      const undo = lines.every(line => line.startsWith(prefix));
      replace(from, end, lines.map(line => undo ? line.slice(prefix.length) : prefix + line).join('\n'));
    } else {
      const selected = value.slice(start, end);
      if (value.slice(0, start).endsWith(prefix) && value.slice(end).startsWith(suffix)) {
        replace(start - prefix.length, end + suffix.length, selected, 0, selected.length);
      } else replace(start, end, prefix + selected + suffix, prefix.length, selected.length);
    }
  };
  buttons.forEach((button, index) => button.addEventListener('click', () => format(index)));
  const keydown = (event: KeyboardEvent) => {
    if (event.isComposing || event.altKey || event.shiftKey || input.readOnly) return;
    if (event.ctrlKey || event.metaKey) {
      const index = formats.findIndex(item => item[4] === event.key.toLowerCase());
      if (event.key === 'Enter') {
        event.preventDefault();
        input.form?.requestSubmit();
      } else if (index >= 0 && preview.hidden) {
        event.preventDefault();
        format(index);
      }
    } else if (event.key === 'Enter' && preview.hidden && input.selectionStart === input.selectionEnd) {
      const cursor = input.selectionStart;
      const line = input.value.slice(0, cursor).split('\n').pop()!;
      const match = /^(\s*)([-*+]|\d{1,6}\.) (.*)$/.exec(line);
      if (!match || (input.value[cursor] && input.value[cursor] !== '\n')) return;
      event.preventDefault();
      const marker = match[2].endsWith('.') ? `${parseInt(match[2]) + 1}.` : match[2];
      if (match[3].trim()) replace(cursor, cursor, `\n${match[1]}${marker} `);
      else replace(cursor - line.length, cursor, '');
    }
  };
  input.addEventListener('keydown', keydown);
  preview.addEventListener('keydown', keydown);
  return () => { if (!preview.hidden) setPreview(false); };
}
