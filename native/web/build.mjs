import { build } from 'esbuild'
import { join } from 'node:path'
import { writeFile, readFile } from 'node:fs/promises'

const output = process.argv[2]
const locales = await build({entryPoints:['web/lib/shared/locales.ts'],bundle:true,write:false,format:'esm'})
const {translations} = await import('data:text/javascript;base64,'+Buffer.from(locales.outputFiles[0].contents).toString('base64'))
const words = Object.fromEntries(Object.entries(translations).map(([key,{en,es}])=>[key,[en,es]]))
for (const line of (await readFile('web/labels.txt','utf8')).trim().split(/\r?\n/)) {
  const [key,en,es]=line.split('|')
  if (!key || !en || !es) throw new Error('Invalid native label: '+line)
  words[key]=[en,es]
}
await writeFile(join(output,'locale.json'),JSON.stringify(words))
for (const page of ['editor','markdown','drawing','media']) {
  const {outputFiles} = await build({
    entryPoints: ['web/pages/'+page+'/main.ts'], bundle: true, write:false,
    outfile: 'panel.js', format:'iife', platform:'browser', target:'chrome105',
    minify:true, legalComments:'inline'
  })
  const js = outputFiles.find(f=>f.path.endsWith('.js')).text
  const css = outputFiles.find(f=>f.path.endsWith('.css'))?.text ?? ''
  const html = '<!DOCTYPE html><meta charset="utf-8">'+
    (page==='media'?'<meta http-equiv="Content-Security-Policy" content="default-src \'none\'; media-src \'self\'; script-src \'unsafe-inline\'; style-src \'unsafe-inline\'; base-uri \'none\'; form-action \'none\'">':
    '<meta http-equiv="Content-Security-Policy" content="default-src \'none\'; script-src \'unsafe-inline\'; style-src \'unsafe-inline\'; base-uri \'none\'; form-action \'none\'">')+
    '<style>html,body,#root{height:100%;margin:0}body{color:#24334c;font:15px/1.7 system-ui;--ink:#24334c;--text-control:14px;--line:#e6eaf2;--line-soft:#f4f6fc;--line-strong:#dce2f5;--accent:#4c56cf;--accent-selected:#e7eaff;--accent-border:#a1b0f5;--accent-light:#f3f5ff;--focus:#4c56cf;--accent-strong:#4c56cf}article{padding:16px;overflow-wrap:anywhere}pre{white-space:pre-wrap;padding:12px;background:#f1f5ff;border-radius:8px}'+css+'html.dark{color-scheme:dark}html.dark body,html.dark .cm-editor,html.dark .cm-content,html.dark .cm-gutters{background:#101928!important;color:#e6edf7!important;--ink:#e6edf7;--line:#344258;--line-soft:#243147;--accent:#aab5ff}html.dark pre,html.dark .cm-activeLine,html.dark .cm-activeLineGutter{background:#243147!important}html.dark .cm-cursor{border-left-color:white!important}</style>'+
    '<div id="root"></div><script>'+js.replace(/<\/script/ig,'<\\/script')+'</script>'
  await writeFile(join(output,page+'.html'),html)
}
