import test from 'node:test'
import assert from 'node:assert/strict'
import {EditorSelection,EditorState} from '@codemirror/state'
import {history,undo,redo} from '@codemirror/commands'
import {runScopeHandlers} from '@codemirror/view'
import {lineShortcuts,insertLineAbove,transformLines} from '../web/pages/editor/lines.ts'

function setup(doc,selection,readonly=false) {
  const view = {
    state:EditorState.create({doc,selection,extensions:[
      history(),lineShortcuts,EditorState.allowMultipleSelections.of(true),EditorState.readOnly.of(readonly),
    ]}),
    dispatch:spec=>{view.state=view.state.update(spec).state},
  }
  return view
}

test('Ctrl+Shift+Enter preserves indents, groups cursors and undoes in one step',()=>{
  const original = '\t alpha\n  beta'
  const selection = EditorSelection.create([3,5,10].map(pos=>EditorSelection.cursor(pos)),2)
  const view = setup(original,selection)
  const event = {key:'Enter',keyCode:13,ctrlKey:true,shiftKey:true}
  assert.equal(runScopeHandlers(view,event,'editor'),true)
  assert.equal(view.state.doc.toString(),'\t \n\t alpha\n  \n  beta')
  assert.deepEqual(view.state.selection.ranges.map(r=>r.head),[2,13])
  assert.equal(view.state.selection.mainIndex,1)
  assert.equal(undo(view),true)
  assert.equal(view.state.doc.toString(),original)
  assert.ok(view.state.selection.eq(selection))
  assert.equal(redo(view),true)
  assert.equal(view.state.doc.lines,4)
})

test('retains selected text, including reversed selections and empty lines',()=>{
  const view = setup('  甲\n乙',{anchor:5,head:1})
  assert.ok(insertLineAbove(view))
  assert.equal(view.state.doc.toString(),'  \n  甲\n乙')
  assert.equal(view.state.selection.main.head,2)
  const blank = setup('')
  assert.ok(insertLineAbove(blank))
  assert.equal(blank.state.doc.toString(),'\n')
  assert.equal(blank.state.selection.main.head,0)
})

test('ignores read-only documents and IME composition',()=>{
  const view = setup('text',undefined,true)
  assert.equal(insertLineAbove(view),false)
  const composing = setup('text')
  composing.composing = true
  assert.equal(insertLineAbove(composing),false)
  assert.equal(transformLines(composing,'trim'),false)
  assert.equal(transformLines(view,'trim'),false)
})

function press(view,key,shiftKey=false) {
  return runScopeHandlers(view,{key,keyCode:key==='F7'?118:119,ctrlKey:true,shiftKey},'editor')
}

test('numeric sorting excludes the next line and keeps selection direction',()=>{
  const view = setup('a10\na2\n0',{anchor:7,head:1})
  assert.ok(press(view,'F7'))
  assert.equal(view.state.doc.toString(),'a2\na10\n0')
  assert.equal(view.state.selection.main.head,0)
  assert.ok(press(view,'F7',true))
  assert.equal(view.state.doc.toString(),'a10\na2\n0')
  assert.ok(undo(view))
  assert.equal(view.state.doc.toString(),'a2\na10\n0')
})

test('deduplicates each block independently and restores all selections',()=>{
  const selection = EditorSelection.create([EditorSelection.range(0,5),EditorSelection.range(8,13)],1)
  const view = setup('a\nA\na\n-\na\nb\na\n',selection)
  assert.ok(press(view,'F8'))
  assert.equal(view.state.doc.toString(),'a\nA\n-\na\nb\n')
  assert.equal(view.state.selection.main.from,6)
  assert.ok(undo(view))
  assert.ok(view.state.selection.eq(selection))
})

test('only trim works without a selection and keeps indentation and Unicode spaces',()=>{
  const view = setup('  甲　 \t\n乙  ')
  assert.equal(transformLines(view,'unique'),false)
  assert.equal(transformLines(view,'ascending'),false)
  assert.ok(press(view,'F8',true))
  assert.equal(view.state.doc.toString(),'  甲　\n乙  ')
  assert.ok(view.state.selection.main.empty)
  assert.equal(view.state.selection.main.head,0)
  assert.ok(press(view,'F8',true))
  assert.ok(undo(view))
  assert.equal(view.state.doc.toString(),'  甲　 \t\n乙  ')
})

test('trim maps a backward selection through removed whitespace',()=>{
  const view = setup('abc  \ndef  ',{anchor:10,head:2})
  assert.ok(transformLines(view,'trim'))
  assert.equal(view.state.doc.toString(),'abc\ndef')
  assert.equal(view.state.selection.main.anchor,7)
  assert.equal(view.state.selection.main.head,2)
})
