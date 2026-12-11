import { indentWithTab } from '@codemirror/commands';
import { Compartment, EditorState } from '@codemirror/state';
import { EditorView, keymap, type ViewUpdate } from '@codemirror/view';
import { basicSetup } from 'codemirror';
import { t } from '../../shared/i18n';
import { languageFor } from './editor-languages';

const editorTheme = EditorView.theme({
  '&': { height: '100%', color: '#25243c', background: '#fff' },
  '&.cm-focused': { outline: 'none' },
  '.cm-scroller': { fontFamily: '"Cascadia Mono", Consolas, ui-monospace, monospace', fontSize: '13px', lineHeight: '1.65' },
  '.cm-content': { padding: '12px 0' },
  '.cm-line': { padding: '0 12px 0 7px' },
  '.cm-gutters': { backgroundColor: '#f8f6fb', color: '#776d88', borderRight: '1px solid #eee9f4' },
  '.cm-activeLine,.cm-activeLineGutter': { backgroundColor: '#f3edf9' },
  '.cm-panel.cm-search': { backgroundColor: '#f8f5fc', color: '#302844' },
});

function localePhrases() {
  return EditorState.phrases.of({
    Find: t('查找'), Replace: t('替换'), next: t('下一个匹配'), previous: t('上一个匹配'),
    all: t('选择全部匹配'), 'replace all': t('全部替换'), replace: t('替换'),
    'match case': t('区分大小写'), regexp: t('正则表达式'), 'by word': t('全字匹配'),
    'close': t('关闭'), 'Go to line': t('转到行'),
  });
}

export function createEditor(parent: HTMLElement, path: string, text: string, onUpdate: (update: ViewUpdate) => void) {
  const language = new Compartment();
  const phrases = new Compartment();
  const view = new EditorView({
    doc: text,
    parent,
    extensions: [
      basicSetup, keymap.of([indentWithTab]), editorTheme, language.of([]), phrases.of(localePhrases()),
      EditorView.contentAttributes.of({ 'aria-label': t('编辑 {0}', [path]), spellcheck: 'false' }),
      EditorView.updateListener.of(onUpdate),
    ],
  });
  let disposed = false;
  void languageFor(path).then(support => {
    if (!disposed) view.dispatch({ effects: language.reconfigure(support) });
  }).catch(error => console.warn(t('语法高亮加载失败'), error));
  return {
    view,
    updateLocale: () => view.dispatch({ effects: phrases.reconfigure(localePhrases()) }),
    destroy: () => { disposed = true; view.destroy(); },
  };
}
