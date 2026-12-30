import {Compartment,StateEffect} from '@codemirror/state'
import {EditorView} from '@codemirror/view'
import {openSearchPanel,closeSearchPanel,searchPanelOpen,gotoLine} from '@codemirror/search'
import './tools.css'
import {createSearchCounter, searchShortcut} from './search'
import {lineShortcuts,lineTools} from './lines'
import {sheetPanel,wordStyle} from './office'
import {createEditor} from '../../lib/features/code-editor/editor-engine'
import {getLocale,setLocale} from '../../lib/shared/i18n'
import {root,bridge,failed} from '../../client'

bridge.request('ready',{}).then(async ({name,text,next,grid})=>{
  const isSheet=!!grid
  const parts = [text]
  while (next != null) {
    const part = await bridge.request('read_part', {offset:next})
    parts.push(part.text)
    next = part.next
  }
  text = parts.join('')
  parts.length = 0
  type Doc = import('@codemirror/state').Text
  let saved: Doc | undefined
  let pending: {ticket:number,doc:Doc} | undefined
  let dirty = false
  let frame = 0
  function reportCursor() {
    if (frame) return
    frame = window.setTimeout(()=>{
      frame = 0
      const {doc,selection} = editor.view.state
      const pos = selection.main.head
      const line = doc.lineAt(pos)
      void bridge.request('cursor',{line:line.number,column:pos-line.from+1,lines:doc.lines})
    },40)
  }
  const wrapping = new Compartment()
  let wrap = false
  let search = false
  function attach(view:EditorView) {
    view.dispatch({effects:StateEffect.appendConfig.of([
      wrapping.of(wrap ? EditorView.lineWrapping : []), lineShortcuts,
      grid ? sheetPanel(grid) : /\.docx$/i.test(name) ? wordStyle : lineTools,
    ])})
  }
  function reportTools(view:EditorView) {
    search = searchPanelOpen(view.state)
    if (search) {
      for (const input of view.dom.querySelectorAll<HTMLInputElement>('.cm-search input.cm-textfield')) {
        const key = input.name === 'replace' ? 'H' : 'F'
        input.title = input.placeholder + ' (Ctrl+' + key + ')'
        input.setAttribute('aria-keyshortcuts','Control+' + key)
      }
      for (const b of view.dom.querySelectorAll<HTMLButtonElement>('.cm-search button[name=next],.cm-search button[name=prev]')) {
        b.title = b.textContent ?? ''
        b.setAttribute('aria-label',b.title)
      }
    }
    void bridge.request('editor_tools',{wrap,search})
  }
  let revision = 0
  const updateCount = createSearchCounter()
  const onUpdate: Parameters<typeof createEditor>[3] = update=>{
    const toggled = searchPanelOpen(update.state) !== search
    if (toggled) reportTools(update.view)
    if (toggled || (search && update.transactions.length)) updateCount(update.view)
    if (update.docChanged) revision++
    if (update.docChanged && saved) {
      const changed = !update.state.doc.eq(saved)
      if (changed !== dirty) {
        dirty = changed
        void bridge.request('changed',{dirty})
      }
    }
    if (update.docChanged || update.selectionSet) reportCursor()
  }
  let editor = createEditor(root,name,text,onUpdate)
  saved = editor.view.state.doc
  attach(editor.view)
  bridge.on('appearance',()=>{
    const language = document.documentElement.lang
    if (language !== getLocale()) {
      setLocale(language)
      editor.updateLocale()
    }
    if (search) updateCount(editor.view)
  })
  if(isSheet)root.addEventListener('sheet-file',e=>{
    const key=(e as CustomEvent).detail
    if(key==='save'||key==='new_sheet'||key==='save_as')void bridge.request('shortcut',{key})
  })
  function setWrap(enabled:boolean) {
    if(isSheet)return
    wrap = enabled
    editor.view.dispatch({effects:wrapping.reconfigure(wrap ? EditorView.lineWrapping : [])})
    reportTools(editor.view)
    editor.view.focus()
  }
  bridge.on('wrap',value=>{if(typeof value==='boolean')setWrap(value)})
  bridge.on('find',value=>{
    if(isSheet)return
    if (value===true) openSearchPanel(editor.view)
    if (value===false) closeSearchPanel(editor.view)
  })
  bridge.on('line_prompt',()=>{if(!isSheet)gotoLine(editor.view)})
  let reload: {ticket:number,revision:number} | undefined
  bridge.on('watch_reload', value=>{
    const {ticket,discard} = value as {ticket:number,discard:boolean}
    reload = {ticket,revision:dirty && !discard ? -1 : revision}
  })
  bridge.on('cancel_reload',ticket=>{
    if (reload?.ticket === ticket) reload = undefined
  })
  bridge.on('reload',async ticket=>{
    const start = reload
    if (!start || start.ticket !== ticket) return
    const stale = ()=>reload !== start || revision !== start.revision || editor.view.composing
    let applied = false
    try {
      const parts:string[] = []
      let offset:number|null|undefined = 0
      while (offset != null && !stale()) {
        const part: {text:string,next?:number|null} = await bridge.request('reload_part',{ticket,offset})
        parts.push(part.text)
        offset = part.next
      }
      if (stale()) return
      const prev = editor
      const {doc,selection} = prev.view.state
      const line = doc.lineAt(selection.main.head)
      // A fresh history keeps discarded drafts out of the undo stack.
      const next = createEditor(document.createElement('div'),name,parts.join(''),onUpdate)
      attach(next.view)
      const target = next.view.state.doc.line(Math.min(line.number,next.view.state.doc.lines))
      let anchor = Math.min(target.to,target.from + selection.main.head - line.from)
      if (anchor < target.to && /[\uDC00-\uDFFF]/.test(target.text[anchor-target.from])) anchor--
      next.view.dispatch({selection:{anchor},scrollIntoView:true})
      const focused = prev.view.hasFocus
      root.replaceChildren(next.view.dom)
      editor = next
      saved = editor.view.state.doc
      dirty = false
      applied = true
      prev.destroy()
      if (focused) editor.view.focus()
      reportCursor()
    } catch {
      // The original editor remains mounted if a part or initialization failed.
    } finally {
      if (reload === start) {
        reload = undefined
        await bridge.request('reload_done',{ticket,applied})
      }
    }
  })
  document.addEventListener('keydown', e=>{
    if (e.isComposing) return
    if (!isSheet && searchShortcut(e,editor.view)) return
    if (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && e.key.toLowerCase()==='z') {
      e.preventDefault()
      if (!e.repeat) setWrap(!wrap)
      return
    }
    if (e.altKey || !(e.ctrlKey || e.metaKey)) return
    if (!e.shiftKey && e.key.toLowerCase()==='g') {
      e.preventDefault()
      e.stopPropagation()
      if(isSheet)editor.view.dom.querySelector<HTMLInputElement>('.sheet-tools input')?.select()
      else gotoLine(editor.view)
      return
    }
    const k = e.key.toLowerCase()
    if(isSheet&&k==='r'&&e.target instanceof Element&&e.target.closest('.sheet-area'))return
    if(isSheet&&k==='s'&&e.target instanceof HTMLInputElement&&e.target.closest('.sheet-tools'))e.target.blur()
    const key = isSheet&&k==='s'&&e.shiftKey?'save_as':isSheet&&k==='n'&&!e.shiftKey?'new_sheet':
      k === 'tab' ? (e.shiftKey ? 'previous' : 'next') :
      e.shiftKey ? null : k === 's' ? 'save' : k === 'r' ? 'reload' : k === 'w' ? 'close' : null
    if (!key) return
    e.preventDefault()
    e.stopPropagation()
    // Let CodeMirror process pending DOM mutations before a close or save.
    if (!e.repeat) queueMicrotask(()=>void bridge.request('shortcut',{key}))
  },true)
  bridge.on('go_to_line', value=>{
    const doc = editor.view.state.doc
    if (typeof value !== 'number' || !Number.isInteger(value) || value<1 || value>doc.lines) return
    editor.view.dispatch({selection:{anchor:doc.line(value).from},scrollIntoView:true})
    editor.view.focus()
    reportCursor()
  })
  bridge.on('save', async value=>{
    if (typeof value !== 'number') return
    const doc = editor.view.state.doc
    const snapshot = doc.toString()
    if (new TextEncoder().encode(snapshot).length > 16 * 1024 * 1024) {
      void bridge.request('oversized', { ticket: value })
      return
    }
    pending = {ticket:value,doc}
    let offset = 0
    let start = 0
    try {
      do {
        let end = Math.min(start + 96 * 1024, snapshot.length)
        if (end < snapshot.length && /[\uDC00-\uDFFF]/.test(snapshot[end])) end--
        const text = snapshot.slice(start,end)
        await bridge.request('snapshot',{ticket:value,text,offset,last:end===snapshot.length})
        offset += new TextEncoder().encode(text).length
        start = end
      } while (start < snapshot.length)
    } catch { /* Host reports the conflict or timeout. */ }
  })
  bridge.on('saved',ticket=>{
    if (!pending || ticket !== pending.ticket) return
    saved = pending.doc
    pending = undefined
    dirty = !editor.view.state.doc.eq(saved)
    void bridge.request('save_ack',{ticket,dirty})
  })
  const firstCell = editor.view.dom.querySelector<HTMLInputElement>('.sheet-area input')
  if (firstCell) firstCell.focus()
  else editor.view.focus()
  await bridge.request('mounted',{})
  reportCursor()
}).catch(failed)
