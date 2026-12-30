import { DrawingTool } from '../../lib/features/tools/drawing'
import { bridge, root, failed } from '../../client'
import './layout.css'

let revision = 0
let requested = 0
function changed() {
  revision++
  void bridge.request('changed', {dirty:true})
}
root.addEventListener('pointerdown', e => { if (e.target instanceof HTMLCanvasElement) changed() }, true)
root.addEventListener('click', e => {
  const op = (e.target as Element).closest<HTMLElement>('[data-drawing-action]')?.dataset.drawingAction
  if (op === 'save') requested = revision
  if (op && ['clear','undo','redo'].includes(op)) changed()
}, true)
root.addEventListener('keydown', e => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's' && !root.querySelector<HTMLButtonElement>('[data-drawing-action=save]')?.disabled) requested = revision
  if ((e.ctrlKey || e.metaKey) && ['z','y'].includes(e.key.toLowerCase())) changed()
}, true)
bridge.on('exported', rev => {
  if (rev === revision) void bridge.request('changed', {dirty:false})
})
const drawing = new DrawingTool(async blob => {
  const rev = requested
  const bytes = new Uint8Array(await blob.arrayBuffer())
  const step = 192 * 1024
  for (let offset = 0; offset < bytes.length; offset += step) {
    let text = ''
    for (const byte of bytes.subarray(offset,offset+step)) text += String.fromCharCode(byte)
    await bridge.request('png',{rev, first:offset===0, last:offset+step>=bytes.length, data:btoa(text)})
  }
  return false
}, message => { void bridge.request('notice', {message}) })
drawing.mount(root)
root.classList.add('drawing-page')
bridge.request('mounted',{}).catch(failed)
