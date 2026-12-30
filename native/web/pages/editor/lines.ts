import {isolateHistory} from '@codemirror/commands'
import {EditorSelection,Text} from '@codemirror/state'
import {keymap,showPanel,type EditorView} from '@codemirror/view'

export function insertLineAbove(view:EditorView) {
  const {state} = view
  if (state.readOnly || view.composing) return false
  const changes = []
  const cursors = []
  let added = 0
  let lastStart = -1
  let main = 0
  for (const range of state.selection.ranges) {
    const line = state.doc.lineAt(range.from)
    // Multiple cursors on the same line should insert just one blank line.
    if (line.from !== lastStart) {
      const indent = /^[ \t]*/.exec(line.text)![0]
      changes.push({from:line.from,insert:Text.of([indent,''])})
      cursors.push(EditorSelection.cursor(line.from + added + indent.length))
      added += indent.length + 1
      lastStart = line.from
    }
    if (range === state.selection.main) main = cursors.length - 1
  }
  view.dispatch({
    changes, selection:EditorSelection.create(cursors,main), scrollIntoView:true,
    userEvent:'input', annotations:isolateHistory.of('full'),
  })
  return true
}

type Operation = 'ascending' | 'descending' | 'unique' | 'trim'

export function transformLines(view:EditorView, operation:Operation) {
  const {state} = view
  if (state.readOnly || view.composing) return false
  const {doc,selection} = state
  const blocks: {from:number,to:number,backward:boolean}[] = []
  let main = 0
  for (const range of selection.ranges) {
    if (range.empty && operation !== 'trim') return false
    const from = doc.lineAt(range.from).from
    // A selection ending at column one excludes that last line.
    const to = doc.lineAt(range.empty ? range.to : range.to - 1).to
    const previous = blocks.at(-1)
    if (previous && previous.to >= from) {
      previous.to = to
      if (range === selection.main) previous.backward = range.anchor > range.head
    } else {
      blocks.push({from,to,backward:range.anchor > range.head})
    }
    if (range === selection.main) main = blocks.length - 1
  }
  const changes = []
  const ranges = []
  let offset = 0
  if (operation === 'trim') {
    // Delete only the suffix so CodeMirror maps cursors and partial selections.
    for (const {from,to} of blocks) {
      let pos = from
      while (pos <= to) {
        const line = doc.lineAt(pos)
        let end = line.length
        while (end && (line.text[end-1] === ' ' || line.text[end-1] === '\t')) end--
        if (end < line.length) changes.push({from:pos+end,to:line.to})
        pos = line.to+1
      }
    }
    if (changes.length) view.dispatch({
      changes,scrollIntoView:true,userEvent:'delete',annotations:isolateHistory.of('full'),
    })
    return true
  }
  const collator = new Intl.Collator(undefined,{numeric:true})
  for (const {from,to,backward} of blocks) {
    const original = doc.sliceString(from,to)
    const lines = original.split('\n')
    const result = operation === 'unique' ? [...new Set(lines)] :
      lines.sort((a,b)=>operation === 'ascending' ? collator.compare(a,b) : collator.compare(b,a))
    const insert = Text.of(result)
    if (insert.toString() !== original) changes.push({from,to,insert})
    const start = from + offset
    const end = start + insert.length
    ranges.push(backward ? EditorSelection.range(end,start) : EditorSelection.range(start,end))
    offset += insert.length - original.length
  }
  if (changes.length) view.dispatch({
    changes,selection:EditorSelection.create(ranges,main),scrollIntoView:true,
    userEvent:'input',annotations:isolateHistory.of('full'),
  })
  return true
}

export const lineShortcuts = keymap.of([
  {key:'Mod-Shift-Enter',run:insertLineAbove},
  {key:'Mod-F7',run:view=>transformLines(view,'ascending'),shift:view=>transformLines(view,'descending')},
  {key:'Mod-F8',run:view=>transformLines(view,'unique')},
  {key:'Mod-Shift-F8',run:view=>transformLines(view,'trim')},
])

const actions = [
  ['ascending','Ctrl+F7','升序','Ascending','Ascendente'],
  ['descending','Ctrl+Shift+F7','降序','Descending','Descendente'],
  ['unique','Ctrl+F8','去重','Remove duplicates','Quitar duplicados'],
  ['trim','Ctrl+Shift+F8','清理行尾空白','Trim line ends','Recortar espacios finales'],
] as const

export const lineTools = showPanel.of(view=>{
  const dom = document.createElement('div')
  dom.className = 'line-tools'
  dom.setAttribute('role','group')
  const buttons = actions.map(([operation,shortcut])=>{
    const button = document.createElement('button')
    button.type = 'button'
    button.name = operation
    button.setAttribute('aria-keyshortcuts',shortcut.replace('Ctrl','Control'))
    button.onmousedown = event=>event.preventDefault()
    button.onclick = ()=>{
      if (transformLines(view,operation)) view.focus()
    }
    dom.append(button)
    return button
  })
  let lastState = ''
  function refresh() {
    const lang = document.documentElement.lang
    const column = lang === 'en' ? 3 : lang === 'es' ? 4 : 2
    const empty = view.state.selection.ranges.some(range=>range.empty)
    const key = [column,empty,view.state.readOnly].join('/')
    if (lastState === key) return
    lastState = key
    const label = ['整理行','Line tools','Herramientas de línea'][column-2]
    dom.setAttribute('aria-label',label)
    buttons.forEach((button,i)=>{
      const action = actions[i]
      button.disabled = view.state.readOnly || (empty && action[0] !== 'trim')
      button.textContent = action[column]
      button.title = label+' · '+action[column]+' ('+action[1]+')'
    })
  }
  refresh()
  return {dom,update(update){
    if (update.selectionSet || update.docChanged ||
        update.transactions.some(tr=>tr.reconfigured)) refresh()
  }}
})
