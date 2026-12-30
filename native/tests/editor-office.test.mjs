import test from 'node:test'
import assert from 'node:assert/strict'
import {findCells,replaceCells,fillRange,jump,parseRange,selectionStats,displayNumber,precision,axis,column,putCells,mergeSelection} from '../web/pages/editor/office.ts'

test('literal search, case, whole-cell matching and formula guards',()=>{
  const sheet={cells:{B2:'a.b',A1:'A.B a.b',A2:'a.b',C2:'axb'},formulas:{A2:'=1'}}
  assert.deepEqual(findCells(sheet,'A.B').map(p=>p.a),['A1','A2','B2'])
  assert.equal(findCells(sheet,'A.B',true,true).length,0)
  assert.deepEqual(replaceCells(sheet,'a.b','$&'),{changed:2,skipped:1})
  assert.equal(sheet.cells.A1,'$& $&')
  assert.equal(sheet.cells.A2,'a.b')
  assert.equal(sheet.cells.C2,'axb')
})
test('oversized replacement does not partially modify the sheet',()=>{
  const sheet={cells:{A1:'a',A2:'aa'},formulas:{}}
  assert.throws(()=>replaceCells(sheet,'a','x'.repeat(17000)))
  assert.equal(sheet.cells.A1,'a')
})

test('fills preserve destination styles, source text and reversed selections',()=>{
  const s={cells:{A1:'123',B1:'4'},formulas:{},merges:[],literals:{A1:true},formats:{B2:{b:'1'}}}
  assert.equal(fillRange(s,1,1,0,0,'down'),'')
  assert.equal(s.cells.B2,'4')
  assert.equal(s.literals.A2,true)
  assert.equal(fillRange(s,0,0,1,1,'right'),'')
  assert.equal(s.cells.B2,'123')
  assert.equal(s.literals.B2,true)
  assert.equal(fillRange(s,0,0,1,1,'value','新内容'),'')
  assert.deepEqual(Object.values(s.cells),Array(4).fill('新内容'))
  assert.equal(s.formats.B2.b,'1')
})
test('fill rejects protected ranges before changing any cells',()=>{
  const s={cells:{A1:'x'},formulas:{B3:'=1'},merges:[]}
  assert.match(fillRange(s,0,0,2,1,'down'),/B3/)
  s.merges=['A2:B2']
  assert.match(fillRange(s,0,0,2,1,'value','new'),/A2:B2/)
  assert.deepEqual(s.cells,{A1:'x'})
})

test('range input accepts absolute references and checks both endpoints',()=>{
  assert.deepEqual(parseRange(' $b$2 : f100 '),[{r:1,c:1},{r:99,c:5}])
  assert.ok(parseRange('XFD1048576'))
  for(const a of ['A0','A1:XFE1','A1:B1048577','A1:','A1:B2:C3'])assert.equal(parseRange(a),null)
})
test('navigation follows occupied blocks, sparse gaps and formula cells',()=>{
  const s={cells:{A1:'1',A2:'2',A3:'3',D4:'4'},formulas:{A999999:'=1'},merges:['D4:F4']}
  assert.equal(jump(s,0,0,'ArrowDown').r,2)
  assert.equal(jump(s,2,0,'ArrowDown').r,999998)
  assert.equal(jump(s,999998,0,'ArrowUp').r,2)
  assert.equal(jump(s,0,0,'ArrowRight').c,16383)
  assert.deepEqual(jump(s,0,0,'End'),{r:999998,c:5})
})

test('selection counts text and uncached formulas without summing them',()=>{
  const sheet={cells:{A1:'001',A2:'123',B1:'-5',B2:'3',C4:'100'},literals:{A2:true},formulas:{B2:'=1+2',B3:'=1'}}
  assert.deepEqual(selectionStats(sheet,2,1,0,0),{count:5,n:2,sum:-2,average:-1,min:-5,max:3})
  assert.equal(selectionStats(sheet,0,0,1048575,1).sum,-2)
  assert.equal(selectionStats(sheet,0,0,1,0).average,null)
})

test('sparse edits cross former page and preview limits',()=>{
  const s={cells:{A1:'001'},formulas:{},merges:[]}
  assert.equal(column(16383),'XFD')
  assert.ok(putCells(s,299,59,'a\tb\r\nc\td'))
  assert.deepEqual(s.cells,{A1:'001',BH300:'a',BI300:'b',BH301:'c',BI301:'d'})
})
test('formula and boundary checks reject the entire paste',()=>{
  const s={cells:{},formulas:{B1:'=1'},merges:[]}
  assert.equal(putCells(s,0,0,'a\tb'),false)
  assert.equal(putCells(s,1048575,0,'a\nb'),false)
  assert.equal(putCells(s,0,16383,'a\tb'),false)
  s.merges=['A2:B2']
  assert.equal(putCells(s,1,1,'x'),false)
  assert.deepEqual(s.cells,{})
})

test('merge respects content, formulas, reverse selections and unmerge',()=>{
  const s={cells:{A1:'标题',B2:'值'},formulas:{C2:'=2'},merges:[]}
  assert.match(mergeSelection(s,0,0,1,2),/B2/)
  delete s.cells.B2
  assert.match(mergeSelection(s,0,0,1,2),/C2/)
  assert.equal(mergeSelection(s,0,2,0,0),'')
  assert.deepEqual(s.merges,['A1:C1'])
  assert.equal(s.formats.A1.horizontal,'center')
  assert.ok(mergeSelection(s,0,1,1,2))
  assert.equal(mergeSelection(s,0,0,0,0),'')
  assert.deepEqual(s.merges,[])
  assert.equal(s.cells.A1,'标题')
})

test('variable widths and heights map the exact boundary and distant rows',()=>{
  const a=axis(1048576,28,{1:41,4:60,1048576:77})
  assert.equal(a.start(0),0)
  assert.equal(a.at(40),0)
  assert.equal(a.at(41),1)
  assert.equal(a.start(4),41+28*2+60)
  assert.equal(a.size(3),60)
  assert.equal(a.at(a.start(1048576)-1),1048575)
  assert.equal(a.at(a.start(900000)),900000)
})

test('number formats leave numeric text intact and preserve per-cell precision',()=>{
  assert.equal(displayNumber('0.125','0.00%'),'12.50%')
  assert.equal(displayNumber('1234.5','#,##0.00'),'1,234.50')
  assert.equal(displayNumber('00123','0.00'),'00123')
  assert.equal(displayNumber('123','0.00',true),'123')
  assert.equal(displayNumber('1234.5','"¥"#,##0.00'),'¥1,234.50')
  assert.equal(precision('0%',1,''),'0.0%')
  assert.equal(precision('0.00%',-1,''),'0.0%')
  assert.equal(precision('#,##0',-1,''),'#,##0')
  assert.equal(precision('id:14',1,''),'id:14')
  assert.equal(precision('',1,'2.31'),'0.000')
})
