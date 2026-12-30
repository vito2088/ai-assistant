import test from 'node:test'
import assert from 'node:assert/strict'
import {parseHTML} from 'linkedom'
import {EditorView} from '@codemirror/view'
import {searchPanelOpen,openSearchPanel,closeSearchPanel,SearchQuery,setSearchQuery} from '@codemirror/search'
import {createSearchCounter, searchShortcut} from '../web/pages/editor/search.ts'
import {lineTools} from '../web/pages/editor/lines.ts'
import {EditorState} from '@codemirror/state'

test('line toolbar follows selection, locale and read-only state',()=>{
  const {view} = setup('b\na',[lineTools])
  view.focus = ()=>{}
  try {
    const button = name=>view.dom.querySelector('.line-tools button[name='+name+']')
    assert.ok(button('ascending').disabled)
    assert.ok(!button('trim').disabled)
    document.documentElement.lang = 'es'
    view.dispatch({selection:{anchor:0,head:3}})
    assert.equal(button('unique').textContent,'Quitar duplicados')
    assert.ok(!button('ascending').disabled)
    button('ascending').click()
    assert.equal(view.state.doc.toString(),'a\nb')
    openSearchPanel(view)
    assert.ok(button('descending'))
  } finally { view.destroy() }
  const locked = setup('a ',[lineTools,EditorState.readOnly.of(true)]).view
  try {
    locked.dispatch({selection:{anchor:0,head:2}})
    assert.ok([...locked.dom.querySelectorAll('.line-tools button')].every(b=>b.disabled))
  } finally { locked.destroy() }
})

function setup(doc,extensions = []) {
  const {window,document} = parseHTML('<html><head></head><body></body></html>')
  Object.assign(globalThis, {window,document,MutationObserver:window.MutationObserver,
    requestAnimationFrame:()=>1,cancelAnimationFrame:()=>{}})
  document.hasFocus = () => false
  document.getSelection = () => null
  let selected
  window.HTMLInputElement.prototype.select = function () { selected = this }
  const view = new EditorView({doc,parent:document.body,extensions})
  return {view,window,selection:()=>selected}
}

test('find and replace switch fields without changing the query or document', () => {
  const {view,window,selection} = setup('hello world')
  function press(key,extra={}) {
    const event = Object.assign(new Event('keydown',{cancelable:true}),{key,ctrlKey:true},extra)
    searchShortcut(event,view)
    return event.defaultPrevented
  }
  try {
    assert.equal(press('h',{isComposing:true}),false)
    assert.equal(press('f',{shiftKey:true}),false)
    assert.equal(press('h',{altKey:true}),false)
    assert.equal(searchPanelOpen(view.state),false)
    assert.equal(press('h'),true)
    let selected = selection()
    assert.equal(selected.name,'search')
    selected.value = 'hello'
    selected.dispatchEvent(new window.Event('change'))
    assert.equal(press('h'),true)
    selected = selection()
    assert.equal(selected.name,'replace')
    selected.value = 'other'
    selected.dispatchEvent(new window.Event('change'))
    assert.equal(press('f'),true)
    selected = selection()
    assert.equal(selected.name,'search')
    assert.equal(selected.value,'hello')
    assert.equal(press('H',{ctrlKey:false,metaKey:true}),true)
    assert.equal(selection().value,'other')
    assert.equal(view.state.doc.toString(),'hello world')
  } finally {
    view.destroy()
  }
})

test('jump validates the index, cancels and discards stale positions', async ()=>{
  const update = createSearchCounter()
  const {view,window} = setup('甲1 甲2 甲3',[EditorView.updateListener.of(u=>update(u.view))])
  view.focus = ()=>{}
  const open = ()=>{
    view.dom.querySelector('.search-count button').click()
    return view.dom.querySelector('.search-count input')
  }
  function press(input,value,key='Enter') {
    input.value = value
    input.dispatchEvent(Object.assign(new window.Event('keydown',{bubbles:true,cancelable:true}),{key}))
  }
  try {
    openSearchPanel(view)
    view.dispatch({effects:setSearchQuery.of(new SearchQuery({search:'甲\\d',regexp:true}))})
    await new Promise(resolve=>setTimeout(resolve,200))
    const first = open()
    for (const value of ['0','4','1.5','1e0']) {
      press(first,value)
      assert.equal(first.getAttribute('aria-invalid'),'true')
      assert.equal(view.state.selection.main.head,0)
    }
    press(first,'3')
    assert.equal(view.state.sliceDoc(view.state.selection.main.from,view.state.selection.main.to),'甲3')
    assert.equal(view.dom.querySelector('.search-count').textContent,'3 / 3')
    const second = open()
    assert.equal(second.value,'3')
    press(second,'2','Escape')
    assert.ok(searchPanelOpen(view.state))
    assert.equal(view.state.selection.main.head,8)
    const stale = open()
    view.dispatch({changes:{from:0,insert:'X'}})
    press(stale,'1')
    assert.equal(view.state.selection.main.head,9)
    closeSearchPanel(view)
  } finally {view.destroy()}
})

test('count tracks selections, edits, search options and limits', async () => {
  const update = createSearchCounter()
  const {view} = setup('hello Hello', [EditorView.updateListener.of(u=>update(u.view))])
  const label = ()=>view.dom.querySelector('.search-count')?.textContent
  const wait = ()=>new Promise(resolve=>setTimeout(resolve,200))
  const search = (search,options={})=>view.dispatch({
    effects:setSearchQuery.of(new SearchQuery({search,...options}))
  })
  try {
    openSearchPanel(view)
    assert.equal(label(),'')
    search('missing')
    search('hello')
    await wait()
    assert.equal(label(),'– / 2')
    view.dispatch({selection:{anchor:6,head:11}})
    assert.equal(label(),'2 / 2')
    search('hello',{caseSensitive:true})
    await wait()
    assert.equal(label(),'– / 1')
    view.dispatch({changes:{from:0,to:5}})
    await wait()
    assert.equal(label(),'无匹配')
    search('[',{regexp:true})
    assert.equal(label(),'正则无效')
    search('x')
    view.dispatch({changes:{from:0,insert:'x\n'.repeat(10001)}})
    await wait()
    assert.equal(label(),'– / 10000+')
    view.dispatch({changes:{from:0,insert:('x'.repeat(99)+'\n').repeat(5300)}})
    assert.equal(label(),'大文件未计数')
    closeSearchPanel(view)
    assert.equal(label(),undefined)
  } finally {
    view.destroy()
  }
})
