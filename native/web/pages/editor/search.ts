import {getSearchQuery,openSearchPanel,searchPanelOpen} from '@codemirror/search'
import type {Text} from '@codemirror/state'
import type {EditorView} from '@codemirror/view'

// Switching fields inside the panel must not replace a typed query with
// whatever text happens to be selected in the document.
export function searchShortcut(event:KeyboardEvent, view:EditorView) {
  if (event.isComposing || event.altKey || event.shiftKey || !(event.ctrlKey || event.metaKey)) return false
  const key = event.key.toLowerCase()
  if (key !== 'h' && key !== 'f') return false
  event.preventDefault()
  event.stopPropagation()
  if (event.repeat) return true
  if (!searchPanelOpen(view.state) || (key === 'f' && view.hasFocus)) {
    openSearchPanel(view)
  }
  const find = view.dom.querySelector<HTMLInputElement>('.cm-search input[name=search]')
  const replace = view.dom.querySelector<HTMLInputElement>('.cm-search input[name=replace]')
  const target = key === 'h' && find?.value && replace ? replace : find
  target?.focus()
  target?.select()
  return true
}

const labels = {
  'zh-CN': ['无匹配', '正则无效', '大文件未计数','跳转到匹配项','输入序号后按 Enter，Esc 取消'],
  en: ['No matches', 'Invalid regex', 'Large file · count off','Go to match','Enter a number and press Enter, Esc to cancel'],
  es: ['Sin resultados', 'Expresión no válida', 'Archivo grande · sin recuento','Ir a coincidencia','Escribe un número y pulsa Enter, Esc para cancelar'],
}

// A single cursor.next() can scan the entire document for a missing string.
// Limit both the document size and the number of positions kept per tab.
const maxMatches = 10000
export function createSearchCounter() {
  let timer: ReturnType<typeof setTimeout> | undefined
  let previousDoc: Text | undefined
  let previousKey = ''
  let positions: {from:number,to:number}[] = []
  let exceeded = false
  function reset() {
    clearTimeout(timer)
    timer = undefined
    previousDoc = undefined
    positions = []
    exceeded = false
  }
  return function update(view:EditorView) {
    const panel = view.dom.querySelector('.cm-search')
    if (!panel || !searchPanelOpen(view.state)) return reset()
    let output = panel.querySelector<HTMLElement>('.search-count')
    if (!output) {
      output = document.createElement('span')
      output.className = 'search-count'
      output.setAttribute('role','status')
      output.setAttribute('aria-atomic','true')
      panel.append(output)
    }
    const query = getSearchQuery(view.state)
    const {doc,selection} = view.state
    const [none, invalid, large, jump, hint] = labels[document.documentElement.lang as keyof typeof labels] ?? labels['zh-CN']
    output.classList.remove('search-warning')
    if (!query.valid || doc.length > (query.regexp ? 65536 : 524288)) {
      reset()
      output.textContent = !query.search ? '' : !query.valid ? invalid : large
      output.classList.toggle('search-warning',!!query.search && !query.valid)
      return
    }
    // Changes to replacement text and cursor movement reuse the same index.
    const key = JSON.stringify([query.search,query.caseSensitive,query.wholeWord,query.regexp,query.literal])
    if (previousDoc !== doc || previousKey !== key) {
      reset()
      previousDoc = doc
      previousKey = key
      output.textContent = '…'
      timer = setTimeout(()=>{
        timer = undefined
        const cursor = query.getCursor(view.state)
        for (let step = cursor.next(); !step.done; step = cursor.next()) {
          if (positions.length === maxMatches) {
            exceeded = true
            break
          }
          const {from,to} = step.value
          positions.push({from,to})
        }
        update(view)
      },160)
      return
    }
    if (timer !== undefined) return
    const {from,to} = selection.main
    const current = positions.findIndex(p=>p.from === from && p.to === to) + 1
    const count = positions.length
    const label = count ? (current || '–') + ' / ' + count + (exceeded ? '+' : '') : none
    output.classList.toggle('search-warning',!count)
    if (!count) {
      output.textContent = label
      return
    }
    if (output.querySelector('input')) return
    const host = output
    let button = host.querySelector('button')
    if (!button) {
      button = document.createElement('button')
      button.type = 'button'
      host.replaceChildren(button)
    }
    if (button.textContent !== label) button.textContent = label
    button.title = jump
    button.setAttribute('aria-label',jump+' '+label)
    button.onclick = ()=>{
      const input = document.createElement('input')
      input.inputMode = 'numeric'
      input.placeholder = '1–'+count
      input.title = hint
      input.setAttribute('aria-label',jump+' 1–'+count+'. '+hint)
      input.value = current ? String(current) : ''
      function cancel() {
        if (input.parentNode === host) {
          host.replaceChildren()
          update(view)
        }
      }
      input.onblur = cancel
      input.oninput = ()=>input.removeAttribute('aria-invalid')
      input.onkeydown = event=>{
        if (event.key !== 'Enter' && event.key !== 'Escape') return
        event.stopPropagation()
        if (event.isComposing) return
        event.preventDefault()
        if (event.key === 'Escape') {
          cancel()
          host.querySelector('button')?.focus()
          return
        }
        const n = Number(input.value)
        if (!/^\d+$/.test(input.value) || n < 1 || n > count) {
          input.setAttribute('aria-invalid','true')
          input.select()
          return
        }
        if (input.parentNode !== host || previousDoc !== doc || previousKey !== key) return
        const {from,to} = positions[n-1]
        cancel()
        view.dispatch({selection:{anchor:from,head:to},scrollIntoView:true})
        view.focus()
      }
      host.replaceChildren(input)
      input.focus()
      input.select()
    }
  }
}
