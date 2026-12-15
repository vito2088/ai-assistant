type PreviewFormat = { kind: 'text' } | { kind: 'workbook' } | { kind: 'pdf' } | { kind: 'document' }
  | { kind: 'delimited'; delimiter: ',' | '\t' }
  | { kind: 'image' | 'audio' | 'video'; mime: string };

const textExtensions = new Set(`txt text log md markdown rst adoc asciidoc nfo ini cfg conf config env properties toml yaml yml
  json jsonc jsonl ndjson xml xsd html htm css scss less js jsx ts tsx mjs cjs vue svelte astro
  py pyw rs c h cpp cc cxx hpp java cs go rb php sql sh bash zsh fish ps1 bat cmd kt kts swift lua
  r dart zig gradle groovy cmake diff patch tex bib srt vtt`.split(/\s+/));
const textNames = new Set(['readme', 'license', 'changelog', 'authors', 'makefile', 'dockerfile', 'containerfile', 'gemfile', 'rakefile', '.gitignore', '.gitattributes', '.editorconfig', '.npmrc']);
const workbooks = new Set(['xls', 'xlsx', 'xlsm', 'xlsb', 'xlam', 'ods']);
const media: Record<string, string> = {
  png: 'image/png', apng: 'image/apng', jpg: 'image/jpeg', jpeg: 'image/jpeg', jfif: 'image/jpeg', gif: 'image/gif',
  webp: 'image/webp', avif: 'image/avif', bmp: 'image/bmp', ico: 'image/x-icon', svg: 'image/svg+xml',
  mp3: 'audio/mpeg', wav: 'audio/wav', flac: 'audio/flac', aac: 'audio/aac', m4a: 'audio/mp4',
  ogg: 'audio/ogg', oga: 'audio/ogg', opus: 'audio/ogg',
  mp4: 'video/mp4', m4v: 'video/mp4', mov: 'video/quicktime', webm: 'video/webm', ogv: 'video/ogg', mkv: 'video/x-matroska',
};

export function previewFormat(filename: string): PreviewFormat | undefined {
  const name = filename.toLowerCase();
  const extension = name.includes('.') ? name.slice(name.lastIndexOf('.') + 1) : '';
  if (extension === 'pdf') return { kind: 'pdf' };
  if (workbooks.has(extension)) return { kind: 'workbook' };
  if (extension === 'docx' || extension === 'odt') return { kind: 'document' };
  if (extension === 'csv' || extension === 'tsv') return { kind: 'delimited', delimiter: extension === 'csv' ? ',' : '\t' };
  if (Object.hasOwn(media, extension)) {
    const mime = media[extension];
    return { kind: mime.split('/')[0] as 'image' | 'audio' | 'video', mime };
  }
  if (textExtensions.has(extension) || textNames.has(name)) return { kind: 'text' };
}
