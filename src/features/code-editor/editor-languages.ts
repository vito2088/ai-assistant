import type { Extension } from '@codemirror/state';

export function languageFor(path: string): Promise<Extension> {
  const extension = path.split('.').pop()?.toLowerCase();
  switch (extension) {
    case 'js': case 'mjs': case 'cjs': case 'jsx':
    case 'ts': case 'mts': case 'cts': case 'tsx':
      return import('@codemirror/lang-javascript').then(({ javascript }) => javascript({
        jsx: extension === 'jsx' || extension === 'tsx',
        typescript: extension === 'ts' || extension === 'tsx' || extension === 'mts' || extension === 'cts',
      }));
    case 'json': return import('@codemirror/lang-json').then(({ json }) => json());
    case 'html': case 'htm': return import('@codemirror/lang-html').then(({ html }) => html());
    case 'css': return import('@codemirror/lang-css').then(({ css }) => css());
    case 'md': case 'markdown': return import('@codemirror/lang-markdown').then(({ markdown }) => markdown());
    case 'py': case 'pyw': return import('@codemirror/lang-python').then(({ python }) => python());
    case 'rs': return import('@codemirror/lang-rust').then(({ rust }) => rust());
    case 'sql': return import('@codemirror/lang-sql').then(({ sql }) => sql());
    default: return Promise.resolve([]);
  }
}
