import { svgIcon } from '../../shared/icons';
import { previewFormat } from './preview-formats';
import './file-icons.css';

const extensions = {
  code: new Set('js jsx ts tsx mjs cjs py pyw rs c h cpp cc cxx hpp java cs go rb php sql sh bash zsh fish ps1 bat cmd kt kts swift lua r dart zig gradle groovy cmake html htm css scss less vue svelte astro json jsonc jsonl xml yaml yml toml ini cfg env'.split(' ')),
  archive: new Set('zip 7z rar gz tgz tar bz2 xz zst cab iso'.split(' ')),
  image: new Set('tif tiff heic heif raw psd ai'.split(' ')),
  audio: new Set('wma aiff mid midi'.split(' ')),
  video: new Set('avi mpeg mpg wmv flv m2ts 3gp'.split(' ')),
  document: new Set('doc docm rtf pages'.split(' ')),
  presentation: new Set('ppt pptx pptm odp key'.split(' ')),
};

function iconForFile(filename: string) {
  const name = filename.toLowerCase();
  const extension = name.includes('.') ? name.slice(name.lastIndexOf('.') + 1) : '';
  const preview = previewFormat(name);
  switch (preview?.kind) {
    case 'workbook':
    case 'delimited': return 'table';
    case 'pdf':
    case 'document':
    case 'image':
    case 'audio':
    case 'video': return preview.kind;
  }
  for (const [icon, supported] of Object.entries(extensions) as [keyof typeof extensions, Set<string>][]) {
    if (supported.has(extension)) return icon;
  }
  if (['makefile', 'dockerfile', 'containerfile', '.gitignore', '.editorconfig'].includes(name)) return 'code';
  return 'file';
}

export function fileIcon(filename: string, directory: boolean) {
  const icon = directory ? 'folder' : iconForFile(filename);
  return `<span class="file-type-icon file-type-${icon}">${svgIcon(icon)}</span>`;
}
