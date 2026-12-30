import {showPanel,EditorView} from '@codemirror/view'
import {undo,redo,isolateHistory} from '@codemirror/commands'

export const wordStyle = [
  EditorView.lineWrapping,
  EditorView.editorAttributes.of({class:'basic-word'}),
]

type Sizes=Record<number,number>
type AxisKey='widths'|'heights'
// Prefix adjustments keep both directions logarithmic even near row 1,048,576.
export function axis(count:number,normal:number,overrides:Sizes={},min=1,max=1785){
  const clamp=(value:number)=>Math.max(min,Math.min(max,value))
  const step=clamp(normal)
  const keys=Object.keys(overrides).map(Number).filter(k=>k>0&&k<=count).sort((a,b)=>a-b)
  const sums=[0]
  for(const k of keys)sums.push(sums[sums.length-1]+clamp(overrides[k])-step)
  function start(i:number){
    let lo=0,hi=keys.length
    while(lo<hi){
      const mid=(lo+hi)>>>1
      if(keys[mid]<=i)lo=mid+1
      else hi=mid
    }
    return i*step+sums[lo]
  }
  function at(px:number){
    let lo=0,hi=count
    while(lo+1<hi){
      const mid=(lo+hi)>>>1
      if(start(mid)<=px)lo=mid
      else hi=mid
    }
    return lo
  }
  return {start,at,size:(i:number)=>clamp(overrides[i+1]??step)}
}
type Format=Record<string,string>
type Sheet = {literals?:Record<string,boolean>,widths?:Sizes,heights?:Sizes,default_width?:number,default_height?:number,name:string,cells:Record<string,string>,formulas:Record<string,string>,merges:string[],formats?:Record<string,Format>,base?:Format}
const rows=1048576, cols=16384, width=112, height=28, gutter=62
export function column(c:number):string {
  return (c<26?'':column(Math.floor(c/26)-1))+String.fromCharCode(65+c%26)
}
const address=(r:number,c:number)=>column(c)+(r+1)
function point(a:string) {
  const letters=a.match(/^[A-Z]+/)![0]
  return {r:Number(a.slice(letters.length))-1,c:[...letters].reduce((n,l)=>26*n+l.charCodeAt(0)-64,0)-1}
}
export function parseRange(input:string){
  const parts=input.trim().toUpperCase().split(/\s*:\s*/)
  if(parts.length>2||parts.some(a=>!/^[$]?[A-Z]{1,3}[$]?[1-9]\d{0,6}$/.test(a)))return null
  const [a,b=a]=parts.map(s=>point(s.replaceAll('$','')))
  if(Math.max(a.r,b.r)>=rows||Math.max(a.c,b.c)>=cols)return null
  return [a,b]
}
export function jump(sheet:Sheet,r:number,c:number,key:string){
  if(key==='Home')return {r:0,c:0}
  if(key==='End'){
    let y=0,x=0
    for(const a of [...Object.keys(sheet.cells),...Object.keys(sheet.formulas),...sheet.merges.map(m=>m.split(':')[1])]){
      const p=point(a)
      y=Math.max(y,p.r);x=Math.max(x,p.c)
    }
    return {r:y,c:x}
  }
  const vertical=key==='ArrowUp'||key==='ArrowDown'
  const sign=key==='ArrowUp'||key==='ArrowLeft'?-1:1
  const pos=vertical?r:c,limit=sign<0?0:(vertical?rows:cols)-1
  const occupied=(i:number)=>{
    const a=vertical?address(i,c):address(r,i)
    return a in sheet.cells||a in sheet.formulas
  }
  let dest=limit
  if(pos!==limit&&occupied(pos)&&occupied(pos+sign)){
    dest=pos+sign
    while(dest!==limit&&occupied(dest+sign))dest+=sign
  }else{
    // Jump across gaps without stepping through a million empty rows.
    for(const a of [...Object.keys(sheet.cells),...Object.keys(sheet.formulas)]){
      const p=point(a)
      if(vertical?p.c!==c:p.r!==r)continue
      const i=vertical?p.r:p.c
      if((i-pos)*sign>0&&(i-dest)*sign<0)dest=i
    }
  }
  return vertical?{r:dest,c}:{r,c:dest}
}
export function mergeSelection(sheet:Sheet,r:number,c:number,endR:number,endC:number){
  const top=Math.min(r,endR),left=Math.min(c,endC),bottom=Math.max(r,endR),right=Math.max(c,endC)
  const anchor=address(top,left)
  const inside=(y:number,x:number)=>y>=top&&y<=bottom&&x>=left&&x<=right
  const hits=sheet.merges.filter(m=>{
    const [a,b]=m.split(':').map(point)
    return a.r<=bottom&&b.r>=top&&a.c<=right&&b.c>=left
  })
  if(hits.length){
    if(hits.length!==1)return '选区包含多个合并区域'
    const [a,b]=hits[0].split(':').map(point)
    if((r!==endR||c!==endC)&&(!inside(a.r,a.c)||!inside(b.r,b.c)))return '请选择完整的合并区域'
    sheet.merges=sheet.merges.filter(m=>m!==hits[0])
    return ''
  }
  if(r===endR&&c===endC)return '请先选择多个单元格'
  if((bottom-top+1)*(right-left+1)>20000)return '一次最多合并 2 万格'
  for(let y=top;y<=bottom;y++)for(let x=left;x<=right;x++){
    const key=address(y,x)
    if(key!==anchor&&(sheet.cells[key]||sheet.formulas[key]))return key+' 有内容，请先移出'
  }
  sheet.merges.push(anchor+':'+address(bottom,right))
  const formats=sheet.formats??={}
  const f={...(formats[anchor]??sheet.base??{}),horizontal:'center',vertical:'center'}
  formats[anchor]=f
  return ''
}

const numberPresets:Record<string,string>={general:'',decimal:'0.00',grouped:'#,##0',percent:'0.00%',currency:'"¥"#,##0.00'}
const formatters=new Map<string,Intl.NumberFormat>()
function numericValue(raw:string){
  return /^[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$/i.test(raw)
    &&Number.isFinite(Number(raw))&&raw.replace(/\D/g,'').length<=15&&!/^-?0\d/.test(raw)
}
export function selectionStats(sheet:Sheet,r:number,c:number,y:number,x:number){
  const top=Math.min(r,y),bottom=Math.max(r,y),left=Math.min(c,x),right=Math.max(c,x)
  let count=0,n=0,sum=0,correction=0,min=Infinity,max=-Infinity
  function add(a:string){
    const raw=sheet.cells[a]
    if(!raw&&!sheet.formulas[a])return
    count++
    if(!raw||sheet.literals?.[a]||!numericValue(raw))return
    const value=Number(raw),next=sum+value
    // Compensate for cancellation when combining large and small amounts.
    correction+=Math.abs(sum)>=Math.abs(value)?(sum-next)+value:(value-next)+sum
    sum=next
    min=Math.min(min,value);max=Math.max(max,value);n++
  }
  if((bottom-top+1)*(right-left+1)<=20000){
    for(let i=top;i<=bottom;i++)for(let j=left;j<=right;j++)add(address(i,j))
  }else{
    for(const a of new Set([...Object.keys(sheet.cells),...Object.keys(sheet.formulas)])){
      const p=point(a)
      if(p.r>=top&&p.r<=bottom&&p.c>=left&&p.c<=right)add(a)
    }
  }
  const total=sum+correction
  return {count,n,sum:total,average:n?total/n:null,min:n?min:null,max:n?max:null}
}
function kindOf(code=''){
  if(!code)return 'general'
  if(code.startsWith('id:'))return 'custom'
  if(code.endsWith('%'))return 'percent'
  if(code.startsWith('"¥"'))return 'currency'
  return code.includes(',')?'grouped':'decimal'
}
export function precision(code:string,delta:number,raw:string){
  const kind=kindOf(code)
  if(kind==='custom')return code
  const digits=(code||raw).split('.')[1]?.match(/^\d+/)?.[0].length??0
  const n=Math.max(0,Math.min(10,digits+delta))
  const pattern=numberPresets[kind].split('.')[0]||'0'
  return pattern.replace('%','')+(n?'.'+'0'.repeat(n):'')+(kind==='percent'?'%':'')
}
export function displayNumber(raw:string,code='',literal=false){
  if(!code||literal||!numericValue(raw)||kindOf(code)==='custom')return raw
  let fmt=formatters.get(code)
  if(!fmt){
    const digits=code.match(/\.([0]+)/)?.[1].length??0
    const kind=kindOf(code)
    fmt=new Intl.NumberFormat('zh-CN',{
      style:kind==='percent'?'percent':kind==='currency'?'currency':'decimal',
      currency:'CNY',minimumFractionDigits:digits,maximumFractionDigits:digits,useGrouping:code.includes(',')
    })
    formatters.set(code,fmt)
  }
  return fmt.format(Number(raw))
}
export function putCells(sheet:Sheet,row:number,col:number,block:string,maxRows=rows,maxCols=cols) {
  const lines=block.replace(/\r\n?/g,'\n').replace(/\n$/,'').split('\n').map(s=>s.split('\t'))
  if(row<0||col<0||row+lines.length>maxRows||lines.some(l=>col+l.length>maxCols))return false
  const merges=sheet.merges.map(m=>m.split(':').map(point))
  const changes=new Map<string,string>()
  for(const [i,line] of lines.entries())for(const [j,value] of line.entries()){
    const a=address(row+i,col+j)
    if(value.length>32767||a in sheet.formulas)return false
    if(merges.some(([p,q])=>row+i>=p.r&&row+i<=q.r&&col+j>=p.c&&col+j<=q.c&&(row+i!==p.r||col+j!==p.c)))return false
    changes.set(a,value)
  }
  for(const [a,v] of changes){
    if(sheet.literals&&v!==sheet.cells[a])delete sheet.literals[a]
    if(v)sheet.cells[a]=v
    else delete sheet.cells[a]
  }
  if(sheet.literals&&!Object.keys(sheet.literals).length)delete sheet.literals
  return true
}

type FillMode='down'|'right'|'value'
export function fillRange(sheet:Sheet,r:number,c:number,y:number,x:number,mode:FillMode,value=''){
  const top=Math.min(r,y),bottom=Math.max(r,y),left=Math.min(c,x),right=Math.max(c,x)
  if(mode==='down'&&top===bottom)return '请至少选择两行'
  if(mode==='right'&&left===right)return '请至少选择两列'
  if((bottom-top+1)*(right-left+1)>20000)return '一次最多填充 2 万格'
  if(value.length>32767)return '单元格内容过长'
  for(const range of sheet.merges){
    const [a,b]=range.split(':').map(point)
    if(a.r<=bottom&&b.r>=top&&a.c<=right&&b.c>=left)return '包含合并区域 '+range
  }
  const changes=new Map<string,[string,boolean]>()
  let length=0
  for(let i=top;i<=bottom;i++)for(let j=left;j<=right;j++){
    const dest=address(i,j)
    if(dest in sheet.formulas)return dest+' 是公式，无法填充'
    const src=mode==='down'?address(top,j):address(i,left)
    if(mode!=='value'&&src===dest)continue
    const raw=mode==='value'?value:sheet.cells[src]??''
    length+=raw.length
    if(length>8388608)return '填充内容超过 8 MiB'
    changes.set(dest,[raw,mode!=='value'&&!!sheet.literals?.[src]])
  }
  for(const [a,[raw,literal]] of changes){
    if(raw)sheet.cells[a]=raw
    else delete sheet.cells[a]
    if(literal)(sheet.literals??={})[a]=true
    else if(sheet.literals)delete sheet.literals[a]
  }
  if(sheet.literals&&!Object.keys(sheet.literals).length)delete sheet.literals
  return ''
}

export function findCells(sheet:Sheet,query:string,whole=false,sensitive=false){
  if(!query)return []
  const q=sensitive?query:query.toLowerCase()
  return Object.entries(sheet.cells).filter(([,v])=>{
    const value=sensitive?v:v.toLowerCase()
    return whole?value===q:value.includes(q)
  }).map(([a])=>({...point(a),a})).sort((a,b)=>a.r-b.r||a.c-b.c)
}
export function replaceCells(sheet:Sheet,query:string,replacement:string,whole=false,sensitive=false,only?:string){
  const changes=new Map<string,string>()
  const pattern=new RegExp(query.replace(/[.*+?^$()|[\]{}\\]/g,'\\$&'),sensitive?'gu':'giu')
  let skipped=0,length=0
  for(const {a} of findCells(sheet,query,whole,sensitive)){
    if(only&&a!==only)continue
    if(a in sheet.formulas){skipped++;continue}
    const raw=sheet.cells[a]
    const count=whole?1:(raw.match(pattern)?.length??0)
    if(raw.length+count*(replacement.length-query.length)>32767)throw Error(a+' 替换后内容过长')
    const value=whole?replacement:raw.replace(pattern,()=>replacement)
    if(value===raw)continue
    length+=value.length
    if(length>8388608)throw Error('替换内容超过 8 MiB')
    changes.set(a,value)
  }
  for(const [a,value] of changes){
    if(value)sheet.cells[a]=value
    else delete sheet.cells[a]
    if(sheet.literals&&!numericValue(value))delete sheet.literals[a]
  }
  return {changed:changes.size,skipped}
}

export const sheetPanel=(kind:string)=>showPanel.of(view=>{
  const valuesOnly=kind!=='xlsx'
  const rows=kind==='xls'?65536:1048576,cols=kind==='xls'?256:16384
  let book:Sheet[]=JSON.parse(view.state.doc.toString())
  let index=0,r=0,c=0,endR=0,endC=0,drag=false,updating=false,editing=false
  const dom=document.createElement('div')
  dom.className='sheet-panel'
  if(valuesOnly)dom.classList.add('values-only')
  function div(parent:HTMLElement,cls:string){
    const el=document.createElement('div')
    el.className=cls
    parent.append(el)
    return el
  }
  const tools=div(dom,'sheet-tools')
  const name=document.createElement('input'),bar=document.createElement('input')
  const status=document.createElement('span')
  const area=div(dom,'sheet-area'),grid=div(area,'sheet-grid'),footer=div(dom,'sheet-footer')
  const tabs=div(footer,'sheet-tabs'),stats=div(footer,'sheet-stats')
  stats.setAttribute('role','status')
  let lastSelection='',lastDoc=view.state.doc
  function summarize(){
    const key=[index,r,c,endR,endC].join('/')
    if(key===lastSelection&&lastDoc===view.state.doc)return
    lastSelection=key;lastDoc=view.state.doc
    stats.replaceChildren()
    if(r===endR&&c===endC)return
    const s=selectionStats(sheet(),r,c,endR,endC)
    const number=(v:number)=>Number.isFinite(v)?String(Number(v.toPrecision(15))):'超出范围'
    const detail=s.n?'数字 '+s.n+' · 最小值 '+number(s.min!)+' · 最大值 '+number(s.max!):'没有数值'
    function item(label:string,value:number){
      const text=number(value)
      const b=button(stats,label+' '+text,async()=>{
        try{await navigator.clipboard.writeText(text);status.textContent='已复制'+label}
        catch{status.textContent='无法访问剪贴板'}
      })
      b.title=detail+' · 单击复制'+label
      b.onmousedown=e=>e.preventDefault()
    }
    item('计数',s.count)
    if(s.n){item('平均值',s.average!);item('求和',s.sum)}
  }
  const visible=new Map<string,HTMLInputElement>()
  const headers=div(grid,'sheet-heads')
  const sheet=()=>book[index]
  const current=()=>address(r,c)
  function button(parent:HTMLElement,label:string,run:()=>void){
    const b=document.createElement('button')
    b.type='button';b.textContent=label;b.onclick=run;parent.append(b)
    return b
  }
  const ribbon=div(dom,'sheet-ribbon')
  dom.insertBefore(ribbon,tools)
  function group(title:string){
    const el=div(ribbon,'ribbon-group')
    el.setAttribute('role','group')
    el.setAttribute('aria-label',title)
    const top=div(el,'ribbon-row'),bottom=div(el,'ribbon-row')
    div(el,'ribbon-caption').textContent=title
    return [top,bottom]
  }
  const toggles=new Map<HTMLButtonElement,[string,string]>()
  function tool(parent:HTMLElement,title:string,path:string,run:()=>void,label=''){
    const b=button(parent,'',run)
    b.title=title
    b.setAttribute('aria-label',title)
    b.onmousedown=e=>e.preventDefault()
    if(path){
      const svg=document.createElementNS('http://www.w3.org/2000/svg','svg')
      svg.setAttribute('viewBox','0 0 24 24')
      const p=document.createElementNS(svg.namespaceURI,'path')
      p.setAttribute('d',path);svg.append(p);b.append(svg)
    }
    if(label){
      const text=document.createElement('span')
      text.textContent=label
      b.append(text)
    }
    return b
  }
  function styleAt(a:string){return sheet().formats?.[a]??sheet().base??{}}
  let paint:Format|undefined
  function format(key:string,value:string,source?:Format){
    if(valuesOnly){status.textContent='当前格式仅支持编辑内容';return}
    if(view.state.readOnly)return
    editing=false
    if((Math.abs(r-endR)+1)*(Math.abs(c-endC)+1)>20000){
      status.textContent='一次最多设置 2 万格';return
    }
    const formats=sheet().formats??={}
    const base=sheet().base??{}
    for(let y=Math.min(r,endR);y<=Math.max(r,endR);y++)
      for(let x=Math.min(c,endC);x<=Math.max(c,endC);x++){
        const a=address(y,x),f={...(source??styleAt(a))}
        if(key==='reset'){delete formats[a];continue}
        if(key==='precision'){
          const code=precision(f.number||'',Number(value),sheet().cells[a]||'')
          if(code)f.number=code
        }else if(!source){
          const v=key==='edges'&&value==='outline'?
            (x===Math.min(c,endC)?'l':'')+(y===Math.min(r,endR)?'t':'')+
            (x===Math.max(c,endC)?'r':'')+(y===Math.max(r,endR)?'b':''):value
          if(v)f[key]=v
          else delete f[key]
        }
        if([...Object.keys(f),...Object.keys(base)].every(k=>f[k]===base[k]))delete formats[a]
        else formats[a]=f
      }
    if(!Object.keys(formats).length)delete sheet().formats
    commit(true)
  }
  function toggle(parent:HTMLElement,title:string,path:string,key:string,value='1',label=''){
    const b=tool(parent,title,path,()=>format(key,styleAt(current())[key]===value?'':value),label)
    toggles.set(b,[key,value])
    return b
  }
  function fileAction(key:'new_sheet'|'save'|'save_as'){
    finishBar()
    dom.dispatchEvent(new CustomEvent('sheet-file',{bubbles:true,detail:key}))
  }
  const [file,history]=group('文件')
  tool(file,'新建  Ctrl+N','M4 2h10l6 6v14H4zM14 2v6h6M8 14h8M12 10v8',()=>fileAction('new_sheet'),'新建')
  tool(file,'保存  Ctrl+S','M4 3h13l4 4v14H3V3h1M8 3v6h8V3M7 21v-8h10v8',
    ()=>fileAction('save'),'保存')
  tool(history,'另存为  Ctrl+Shift+S','M11 21H3V3h14l4 4v3M8 3v6h8V3M12 21l1-4 7-7 3 3-7 7z',()=>fileAction('save_as'),'另存为')
  tool(history,'撤销  Ctrl+Z','M9 4 3 10l6 6M3 10h11q7 0 7 9',()=>undo(view))
  tool(history,'重做  Ctrl+Y','M15 4l6 6-6 6M21 10H10q-7 0-7 9',()=>redo(view))
  const [clip,copy]=group('剪贴板')
  async function writeClipboard(cut:boolean){
    const text=rangeText()
    if(text===null)return
    const key=current(),page=index,doc=view.state.doc
    try{
      await navigator.clipboard.writeText(text)
      if(cut&&index===page&&key===current()&&doc===view.state.doc&&rangeText()===text)clear()
    }catch{status.textContent='请使用 Ctrl+C 复制'}
  }
  function clear(){
    const v=rangeText(true)
    if(v===null)return
    const y=Math.min(r,endR),x=Math.min(c,endC)
    endR=Math.max(r,endR);endC=Math.max(c,endC);r=y;c=x
    edit(v+'\n',true)
  }
  tool(clip,'粘贴  Ctrl+V','M8 5H4v16h16V5h-4M8 3h8v5H8zM8 12h8M8 16h6',async()=>{
    const key=current(),page=index
    try{const text=await navigator.clipboard.readText()
      if(text&&page===index&&key===current())edit(text,true)
    }catch{status.textContent='请使用 Ctrl+V 粘贴'}
  },'粘贴')
  tool(copy,'剪切','M5 4l14 16M19 4 5 20M9 17a3 3 0 1 1-6 0 3 3 0 1 1 6 0M21 17a3 3 0 1 1-6 0 3 3 0 1 1 6 0',()=>writeClipboard(true))
  tool(copy,'复制  Ctrl+C','M9 9h12v12H9zM6 15H3V3h12v3',()=>writeClipboard(false))
  const brush=tool(clip,'格式刷 · 选择目标区域，Esc 取消','M3 3h18v7H3zM5 10v3h5v7a2 2 0 0 0 4 0v-7h5v-3M8 3v4M12 3v3',()=>{
    paint=paint?undefined:{...styleAt(current())}
    sync()
  })
  const [fonts,marks]=group('字体')
  function select(title:string,values:string[],key:string){
    const el=document.createElement('select')
    el.title=title;el.setAttribute('aria-label',title)
    for(const v of values)el.add(new Option(v,v))
    el.onchange=()=>format(key,el.value)
    fonts.append(el)
    return el
  }
  const family=select('字体',['微软雅黑','宋体','黑体','楷体','等线','Calibri','Arial','Times New Roman'],'name')
  const size=select('字号',[8,9,10,11,12,14,16,18,20,22,24,26,28,32,36].map(String),'sz')
  toggle(marks,'加粗  Ctrl+B','','b','1','B').style.fontWeight='800'
  toggle(marks,'倾斜  Ctrl+I','','i','1','I').style.fontStyle='italic'
  toggle(marks,'下划线  Ctrl+U','','u','1','U').style.textDecoration='underline'
  function picker(title:string,key:string,path:string){
    const el=document.createElement('input')
    el.type='color';el.title=title;el.setAttribute('aria-label',title)
    const b=tool(marks,title,path,()=>el.click())
    el.onchange=()=>format(key,el.value)
    marks.append(el)
    return (v:string)=>{el.value=v;b.style.boxShadow='inset 0 -3px '+v}
  }
  const fillColor=picker('填充颜色','fill','M3 12 12 3l9 9-9 9zM5 3l8 8M3 12h18M21 17v3')
  const ink=picker('字体颜色','color','M5 20 12 3l7 17M8 14h8')
  const [vertical,horizontal]=group('对齐方式')
  toggle(vertical,'顶端对齐','M3 4h18M6 9h12M6 13h12','vertical','top')
  toggle(vertical,'垂直居中','M3 4h18M6 10h12M6 14h12M3 20h18','vertical','center')
  toggle(vertical,'底端对齐','M3 20h18M6 15h12M6 11h12','vertical','bottom')
  toggle(horizontal,'左对齐','M3 5h18M3 10h11M3 15h18M3 20h11','horizontal','left')
  toggle(horizontal,'居中','M3 5h18M6 10h12M3 15h18M6 20h12','horizontal','center')
  toggle(horizontal,'右对齐','M3 5h18M10 10h11M3 15h18M10 20h11','horizontal','right')
  const merge=tool(vertical,'合并居中','M3 3h18v18H3zM3 12h6m-3-3 3 3-3 3M21 12h-6m3-3-3 3 3 3',()=>{
    if(view.state.readOnly)return
    const error=mergeSelection(sheet(),r,c,endR,endC)
    if(error){status.textContent=error;return}
    const y=Math.min(r,endR),x=Math.min(c,endC)
    commit(true);rebuild();go(y,x)
  })
  const borders=document.createElement('select')
  borders.title='边框'
  borders.setAttribute('aria-label','边框')
  borders.className='sheet-borders'
  for(const [label,value] of [['▦',''],['所有边框','ltrb'],['外侧框线','outline'],['下框线','b'],['无边框','clear']])
    borders.add(new Option(label,value))
  borders.options[0].disabled=true
  borders.onchange=()=>{
    format('edges',borders.value==='clear'?'':borders.value)
    borders.selectedIndex=0
  }
  horizontal.append(borders)
  const [numbers,steps]=group('数字')
  const numberSelect=document.createElement('select')
  numberSelect.setAttribute('aria-label','数字格式')
  numberSelect.title='数字格式'
  for(const [value,text] of Object.entries({general:'常规',decimal:'数值',grouped:'千分位',percent:'百分比',currency:'货币',custom:'其他格式'})){
    const option=new Option(text,value)
    option.disabled=value==='custom'
    numberSelect.add(option)
  }
  numberSelect.onchange=()=>format('number',numberPresets[numberSelect.value])
  numbers.append(numberSelect)
  tool(steps,'百分比','M5 19 19 5M9 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0M19 17a2 2 0 1 1-4 0 2 2 0 1 1 4 0',()=>format('number',numberPresets.percent))
  tool(steps,'千分位','M10 13h5v5l-4 3M10 13v4h5',()=>format('number',numberPresets.grouped))
  const minus=tool(steps,'减少小数位','',()=>format('precision','-1'),'.0−')
  const plus=tool(steps,'增加小数位','',()=>format('precision','1'),'.0+')
  function displayed(key:string){
    const raw=sheet().cells[key]??sheet().formulas[key]??''
    return displayNumber(raw,styleAt(key).number,sheet().literals?.[key])
  }
  const [erase,remove]=group('编辑')
  function fill(mode:FillMode,value=''){
    if(view.state.readOnly)return
    const error=fillRange(sheet(),r,c,endR,endC,mode,value)
    if(error){status.textContent=error;return}
    editing=false
    commit(true)
  }
  tool(erase,'向下填充首行内容  Ctrl+D','M4 4h16M12 7v14m-6-6 6 6 6-6',()=>fill('down'))
  tool(remove,'向右填充首列内容  Ctrl+R','M4 4v16M7 12h14m-6-6 6 6-6 6',()=>fill('right'))
  tool(erase,'清除格式','M3 15 14 4l7 7-10 10H9zM7 11l7 7M10 21h11',()=>format('reset',''),'清除格式')
  tool(remove,'清除内容','M3 6h18M9 3h6M6 6l1 15h10l1-15M10 10v7M14 10v7',clear,'清除内容')
  const [search,next]=group('查找')
  if(valuesOnly){
    brush.remove()
    erase.querySelector('[aria-label="清除格式"]')?.remove()
    const hint=div(ribbon,'sheet-kind')
    hint.textContent=kind.toUpperCase()+' · 内容编辑'
    hint.title='按原格式保存单元格内容，格式工具仅适用于 XLSX'
  }
  const find=document.createElement('input')
  find.type='search';find.maxLength=32767;find.placeholder='查找';find.setAttribute('aria-label','查找单元格')
  search.append(find)
  const panel=div(dom,'sheet-replace')
  dom.insertBefore(panel,tools)
  panel.hidden=true
  const replacement=document.createElement('input')
  replacement.placeholder='替换为（留空删除）'
  replacement.setAttribute('aria-label','替换为')
  replacement.maxLength=32767
  panel.append(replacement)
  function option(text:string){
    const label=document.createElement('label'),input=document.createElement('input')
    input.type='checkbox';label.append(input,text);panel.append(label)
    return input
  }
  const whole=option('整格匹配'),sensitive=option('区分大小写')
  const report=document.createElement('span')
  report.setAttribute('role','status')
  const matches=()=>findCells(sheet(),find.value,whole.checked,sensitive.checked)
  function refreshMatches(){
    if(panel.hidden)return
    report.textContent=find.value?'当前表 · '+matches().length+' 格':'请输入查找内容'
  }
  function openSearch(){
    panel.hidden=false;refreshMatches();find.focus();find.select()
  }
  function closeSearch(){
    panel.hidden=true;whole.checked=sensitive.checked=false;go(r,c)
  }
  function seek(back=false){
    if(!find.value){openSearch();return}
    const list=matches()
    if(!list.length){report.textContent=status.textContent='未找到匹配值';return}
    const p=back?(list.findLast(v=>v.r<r||v.r===r&&v.c<c)??list[list.length-1]):
      (list.find(v=>v.r>r||v.r===r&&v.c>c)??list[0])
    const restore=document.activeElement===find
    go(p.r,p.c)
    if(restore)find.focus()
    report.textContent=status.textContent=(list.indexOf(p)+1)+' / '+list.length
  }
  function replace(all:boolean){
    if(!find.value||view.state.readOnly){find.focus();return}
    if(!all&&!matches().some(p=>p.a===current())){seek();return}
    try{
      const result=replaceCells(sheet(),find.value,replacement.value,whole.checked,sensitive.checked,all?undefined:current())
      if(result.changed&&commit(true)===false){report.textContent='工作簿超过 8 MiB';return}
      if(!all&&matches().length)seek()
      report.textContent='替换 '+result.changed+' 格'+(result.skipped?' · 跳过公式 '+result.skipped+' 格':'')
    }catch(error){report.textContent=(error as Error).message}
  }
  find.oninput=whole.onchange=sensitive.onchange=refreshMatches
  find.onkeydown=e=>{if(e.key==='Enter'&&!e.isComposing){e.preventDefault();seek(e.shiftKey)}}
  tool(next,'上一个  Shift+Enter','M5 15l7-7 7 7',()=>seek(true))
  tool(next,'下一个  Enter','M5 9l7 7 7-7',()=>seek())
  button(search,'替换',openSearch).title='查找和替换  Ctrl+H'
  button(panel,'替换当前',()=>replace(false))
  button(panel,'全部替换',()=>replace(true)).title='仅替换当前工作表中的匹配内容'
  panel.append(report)
  button(panel,'×',closeSearch).setAttribute('aria-label','关闭替换')
  function controls(){
    const f=styleAt(current())
    numberSelect.value=kindOf(f.number)
    minus.disabled=plus.disabled=numberSelect.value==='custom'
    const merged=merges.some(([p,q])=>p.r<=r&&q.r>=r&&p.c<=c&&q.c>=c)
    merge.title=merged?'取消合并':'合并居中'
    merge.setAttribute('aria-label',merge.title)
    merge.setAttribute('aria-pressed',String(merged))
    brush.setAttribute('aria-pressed',String(!!paint))
    grid.classList.toggle('painting',!!paint)
    for(const [b,[k,v]] of toggles)b.setAttribute('aria-pressed',String(f[k]===v))
    for(const [el,v] of [[family,f.name||'Calibri'],[size,f.sz||'11']] as const){
      if(!Array.from(el.options).some(o=>o.value===v))el.add(new Option(v,v))
      el.value=v
    }
    fillColor(f.fill||'#ffdf60');ink(f.color||'#d73343')
  }
  name.setAttribute('aria-label','单元格地址')
  bar.setAttribute('aria-label','编辑栏')
  tools.append(name,'ƒx',bar,status)
  function sync(){
    controls()
    summarize()
    const a=current()
    if(document.activeElement!==name)name.value=a
    bar.readOnly=a in sheet().formulas
    const value=sheet().formulas[a]??sheet().cells[a]??''
    if(!barDraft&&bar.value!==value)bar.value=value
    status.textContent=paint?'请选择格式刷目标':bar.readOnly?'公式只读':r!==endR||c!==endC?a+':'+address(endR,endC):''
    for(const [key,input] of visible){
      const p=point(key)
      input.classList.toggle('selected',(p.r-r)*(p.r-endR)<=0&&(p.c-c)*(p.c-endC)<=0)
      input.classList.toggle('active',key===a)
      const f=styleAt(key)
      input.style.fontWeight=f.b?'700':''
      input.style.fontStyle=f.i?'italic':''
      input.style.textDecoration=f.u?'underline':''
      input.style.fontFamily=f.name||''
      input.style.fontSize=f.sz?f.sz+'pt':''
      input.style.color=f.color||(f.fill?'#17212b':'')
      input.style.backgroundColor=f.fill||''
      input.style.textAlign=f.horizontal||(!sheet().literals?.[key]&&numericValue(sheet().cells[key]??'')?'right':'')
      const border='1px solid currentColor'
      input.style.borderLeft=f.edges?.includes('l')?border:''
      input.style.borderTop=f.edges?.includes('t')?border:''
      input.style.borderRight=f.edges?.includes('r')?border:''
      input.style.borderBottom=f.edges?.includes('b')?border:''
      const space=Math.max(0,(parseFloat(input.style.height)||height)-(Number(f.sz)||11)*1.5-3)
      input.style.paddingTop=f.vertical==='bottom'?space+'px':'0'
      input.style.paddingBottom=f.vertical==='top'?space+'px':'0'
      const val=editing&&key===a&&document.activeElement===input?sheet().cells[key]??'':displayed(key)
      if(input.value!==val)input.value=val
    }
  }
  function edit(value:string,paste=false){
    if(view.state.readOnly||!putCells(sheet(),r,c,value,rows,cols)){
      sync();status.textContent='无法写入，请检查公式或范围';return
    }
    commit(paste)
  }
  function commit(paste:boolean){
    const old=view.state.doc.toString(),next=JSON.stringify(book)
    if(old===next){sync();return}
    if(new TextEncoder().encode(next).length>8388608){
      book=JSON.parse(old);sync();status.textContent='工作簿超过 8 MiB';return false
    }
    let start=0,tail=0
    while(start<old.length&&old[start]===next[start])start++
    while(tail<Math.min(old.length,next.length)-start&&old.at(-1-tail)===next.at(-1-tail))tail++
    updating=true
    try{
      view.dispatch({changes:{from:start,to:old.length-tail,insert:next.slice(start,next.length-tail)},
        userEvent:paste?'input.paste':'input.type',annotations:paste?isolateHistory.of('full'):undefined})
    }finally{updating=false}
    sync()
  }
  area.tabIndex=-1
  function reveal(y:number,x:number){
    area.scrollLeft=Math.max(X.start(x+1)+gutter-area.clientWidth,Math.min(area.scrollLeft,X.start(x)))
    area.scrollTop=Math.max(Y.start(y+1)+height-area.clientHeight,Math.min(area.scrollTop,Y.start(y)))
    render()
  }
  function extend(y:number,x:number){
    endR=Math.max(0,Math.min(rows-1,y));endC=Math.max(0,Math.min(cols-1,x))
    reveal(endR,endC)
    if(!area.contains(document.activeElement))area.focus({preventScroll:true})
  }
  function go(y:number,x:number,step=false){
    for(const [p,q] of merges){
      if(y<p.r||y>q.r||x<p.c||x>q.c)continue
      if(step&&r===p.r&&c===p.c&&x>c)x=q.c+1
      else if(step&&r===p.r&&c===p.c&&y>r)y=q.r+1
      else {y=p.r;x=p.c}
    }
    r=endR=Math.max(0,Math.min(rows-1,y));c=endC=Math.max(0,Math.min(cols-1,x))
    reveal(r,c)
    const target=visible.get(current())
    target?.focus({preventScroll:true});target?.select();editing=false
  }
  name.title='跳转或选择区域，例如 B2:F100 · Ctrl+G'
  name.onblur=()=>{name.value=current()}
  name.onkeydown=e=>{
    if(e.isComposing)return
    if(e.key==='Escape'){go(r,c);return}
    if(e.key!=='Enter')return
    e.preventDefault()
    const range=parseRange(name.value)
    if(!range||range.some(p=>p.r>=rows||p.c>=cols)){status.textContent='无效地址，请输入 A1 或 A1:B5';name.select();return}
    const [a,b]=range
    go(a.r,a.c)
    if(a!==b){endR=b.r;endC=b.c;sync()}
  }
  let barDraft=false
  bar.title='选中区域后输入内容，Ctrl+Enter 批量填充'
  bar.oninput=()=>{
    if(r===endR&&c===endC)edit(bar.value)
    else {barDraft=true;status.textContent='Ctrl+Enter 填充选区'}
  }
  function finishBar(){
    if(barDraft){barDraft=false;edit(bar.value)}
  }
  bar.onblur=finishBar
  bar.onkeydown=e=>{
    if(e.isComposing)return
    if(e.key==='Escape'){barDraft=false;go(r,c);return}
    if(e.key!=='Enter')return
    e.preventDefault()
    if((e.ctrlKey||e.metaKey)&&(r!==endR||c!==endC)){
      const value=bar.value
      barDraft=false
      sync()
      fill('value',value)
    }else{finishBar();go(r+1,c,true)}
  }
  function rangeText(clear=false){
    const lines=[]
    if((Math.abs(r-endR)+1)*(Math.abs(c-endC)+1)>200000)return null
    for(let y=Math.min(r,endR);y<=Math.max(r,endR);y++){
      const line=[]
      for(let x=Math.min(c,endC);x<=Math.max(c,endC);x++)line.push(clear?'':sheet().cells[address(y,x)]??'')
      lines.push(line.join('\t'))
    }
    return lines.join('\n')
  }
  area.oncopy=e=>{
    if(editing)return
    const text=rangeText()
    if(text!==null){e.preventDefault();e.clipboardData?.setData('text/plain',text)}
  }
  area.onpaste=e=>{
    const value=e.clipboardData?.getData('text/plain')
    if(!value||editing&&!/[\r\n\t]/.test(value))return
    e.preventDefault();edit(value,true)
  }
  dom.onkeydown=e=>{
    if(e.isComposing)return
    if(e.key==='Escape'&&!panel.hidden){e.preventDefault();closeSearch();return}
    if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='h'){e.preventDefault();openSearch();return}
    if(e.target===find||e.target===replacement)return
    if(e.key==='Escape'&&paint){paint=undefined;sync();return}
    if((e.ctrlKey||e.metaKey)&&!e.altKey&&/^[biuf]$/i.test(e.key)){
      e.preventDefault()
      const k=e.key.toLowerCase()
      if(k==='f')openSearch()
      else format(k,styleAt(current())[k]?'':'1')
      return
    }
    if((e.ctrlKey||e.metaKey)&&/^[zy]$/i.test(e.key)){
      e.preventDefault();if(e.shiftKey||e.key.toLowerCase()==='y')redo(view);else undo(view)
      return
    }
    if(!area.contains(e.target as Node))return
    if((e.ctrlKey||e.metaKey)&&!e.altKey&&!e.shiftKey&&/^[dr]$/i.test(e.key)){
      e.preventDefault()
      if(!e.repeat)fill(e.key.toLowerCase()==='d'?'down':'right')
      return
    }
    if(!editing&&(e.ctrlKey||e.metaKey)&&/^(Home|End|ArrowUp|ArrowDown|ArrowLeft|ArrowRight)$/.test(e.key)){
      e.preventDefault()
      const p=jump(sheet(),e.shiftKey?endR:r,e.shiftKey?endC:c,e.key)
      if(e.shiftKey)extend(p.r,p.c)
      else go(p.r,p.c)
      return
    }
    if(!editing&&e.key==='Escape'){e.preventDefault();go(r,c);return}
    const step=e.shiftKey?-1:1
    if(e.key==='F2'){e.preventDefault();editing=true;sync();visible.get(current())?.select();return}
    if(!editing&&(e.key==='Delete'||e.key==='Backspace')){
      e.preventDefault();clear()
      return
    }
    const move:Record<string,number[]>={Enter:[step,0],Tab:[0,step],ArrowLeft:[0,-1],ArrowRight:[0,1],ArrowUp:[-1,0],ArrowDown:[1,0]}
    if(e.key in move&&(!editing||!e.key.startsWith('Arrow'))){
      e.preventDefault();const [dy,dx]=move[e.key]
      if(e.shiftKey&&e.key.startsWith('Arrow'))extend(endR+dy,endC+dx)
      else go(r+dy,c+dx,true)
    }
  }
  function cell(y:number,x:number,a:string){
    const input=document.createElement('input')
    input.setAttribute('aria-label',a);input.autocomplete='off'
    input.readOnly=a in sheet().formulas
    input.spellcheck=false
    input.onfocus=()=>{r=endR=y;c=endC=x;editing=false;sync()}
    input.onmousedown=e=>{
      if(e.button||editing&&current()===a)return
      e.preventDefault();drag=true;editing=false
      if(e.shiftKey){endR=y;endC=x;sync();return}
      input.focus({preventScroll:true});input.select();r=endR=y;c=endC=x;sync()
    }
    input.onmouseenter=e=>{if(drag&&e.buttons===1){endR=y;endC=x;sync()}}
    input.ondblclick=()=>{editing=true;sync();input.select()}
    input.onblur=()=>{if(editing){editing=false;input.value=displayed(a)}}
    input.oninput=()=>{r=endR=y;c=endC=x;editing=true;edit(input.value)}
    visible.set(a,input);grid.append(input)
    return input
  }
  function release(){
    if(drag&&paint){
      const source=paint
      paint=undefined
      format('paint','',source)
      controls()
    }
    drag=false
  }
  window.addEventListener('mouseup',release)
  let merges=sheet().merges.map(m=>m.split(':').map(point))
  function colAxis(){return axis(cols,sheet().default_width??width,sheet().widths,20,1785)}
  function rowAxis(){return axis(rows,sheet().default_height??height,sheet().heights,16,545)}
  let X=colAxis(),Y=rowAxis()
  function layout(){
    X=colAxis();Y=rowAxis()
    grid.style.width=gutter+X.start(cols)+'px'
    grid.style.height=height+Y.start(rows)+'px'
  }
  function resize(key:AxisKey,i:number,px:number|null){
    if(view.state.readOnly)return
    const sizes=sheet()[key]??={}
    if(px===null)delete sizes[i+1]
    else sizes[i+1]=Math.round(key==='widths'?Math.max(20,Math.min(1785,px)):Math.max(16,Math.min(545,px)))
    if(!Object.keys(sizes).length)delete sheet()[key]
    commit(true);layout();render()
  }
  const measure=document.createElement('canvas').getContext('2d')!
  function autoFit(key:AxisKey,i:number){
    let pixels=0
    const col=key==='widths'
    const skip=new Set(merges.filter(([a,b])=>col?a.c!==b.c:a.r!==b.r).map(([a])=>address(a.r,a.c)))
    for(const a of new Set([...Object.keys(sheet().cells),...Object.keys(sheet().formulas)])){
      const pos=point(a)
      if((col?pos.c:pos.r)!==i||skip.has(a))continue
      const f=styleAt(a),pt=Number(f.sz)||11
      if(col){
        measure.font=(f.i?'italic ':'')+(f.b?'bold ':'')+pt+'pt "'+(f.name||'Calibri')+'",system-ui'
        const value=displayed(a)
        pixels=Math.max(pixels,Math.ceil(measure.measureText(value).width)+22)
      }else pixels=Math.max(pixels,Math.ceil(pt*1.8)+8)
    }
    resize(key,i,pixels||null)
  }
  let cancelResize:(()=>void)|undefined
  function handle(el:HTMLElement,key:AxisKey,i:number){
    if(valuesOnly)return
    const col=key==='widths'
    const edge=div(el,col?'col-grip':'row-grip')
    edge.title=(col?'列宽':'行高')+' · 拖动调整，双击适配，按住 Alt 单击重置'
    edge.setAttribute('role','separator')
    edge.setAttribute('aria-label',col?column(i)+' 列宽':(i+1)+' 行高')
    edge.setAttribute('aria-orientation',col?'vertical':'horizontal')
    edge.ondblclick=e=>{e.preventDefault();autoFit(key,i)}
    edge.onmousedown=e=>{
      if(e.button!==0||view.state.readOnly)return
      e.preventDefault();e.stopPropagation()
      if(e.altKey){resize(key,i,null);return}
      cancelResize?.()
      const before=(col?X:Y).size(i)
      const initial=col?e.clientX:e.clientY
      const guide=div(grid,col?'col-guide':'row-guide')
      const start=col?gutter+X.start(i):height+Y.start(i)
      guide.hidden=true
      let value=before
      function move(ev:MouseEvent){
        const delta=(col?ev.clientX:ev.clientY)-initial
        value=Math.round(Math.max(col?20:16,Math.min(col?1785:545,before+delta)))
        guide.hidden=false
        guide.style.left=(col?start+value:area.scrollLeft)+'px'
        guide.style.top=(col?area.scrollTop:start+value)+'px'
        status.textContent=(col?'列宽 ':'行高 ')+value+' px'
      }
      function cancel(){
        guide.remove()
        window.removeEventListener('mousemove',move)
        window.removeEventListener('mouseup',finish)
        window.removeEventListener('blur',cancel)
        window.removeEventListener('keydown',escape,true)
        cancelResize=undefined
        status.textContent=''
      }
      function escape(ev:KeyboardEvent){if(ev.key==='Escape')cancel()}
      function finish(ev:MouseEvent){
        if((col?ev.clientX:ev.clientY)!==initial)move(ev)
        cancel()
        if(value!==before)resize(key,i,value)
      }
      cancelResize=cancel
      window.addEventListener('mousemove',move)
      window.addEventListener('mouseup',finish)
      window.addEventListener('blur',cancel)
      window.addEventListener('keydown',escape,true)
    }
  }
  function position(input:HTMLInputElement,y:number,x:number,lastY=y,lastX=x){
    input.style.left=gutter+X.start(x)+'px'
    input.style.top=height+Y.start(y)+'px'
    input.style.width=X.start(lastX+1)-X.start(x)+'px'
    input.style.height=Y.start(lastY+1)-Y.start(y)+'px'
  }
  function render(){
    const left=area.scrollLeft,top=area.scrollTop
    const y0=Math.max(0,Y.at(top)-2),x0=Math.max(0,X.at(left)-1)
    const y1=Math.min(rows,Y.at(top+area.clientHeight)+4)
    const x1=Math.min(cols,X.at(left+area.clientWidth)+3)
    headers.replaceChildren()
    function label(text:string,x:number,y:number,w:number,h=height){
      const el=div(headers,'sheet-label')
      el.textContent=text;el.style.cssText='left:'+x+'px;top:'+y+'px;width:'+w+'px;height:'+h+'px;line-height:'+(h-1)+'px'
      return el
    }
    const used=new Set<string>()
    const covered=new Set<string>()
    for(const [a,b] of merges){
      if(a.r>=y1||a.c>=x1||b.r<y0||b.c<x0)continue
      const key=address(a.r,a.c)
      const input=visible.get(key)??cell(a.r,a.c,key)
      position(input,a.r,a.c,b.r,b.c)
      used.add(key)
      for(let y=Math.max(y0,a.r);y<=Math.min(y1-1,b.r);y++)
        for(let x=Math.max(x0,a.c);x<=Math.min(x1-1,b.c);x++)covered.add(address(y,x))
    }
    for(let x=x0;x<x1;x++)handle(label(column(x),gutter+X.start(x),top,X.size(x)),'widths',x)
    for(let y=y0;y<y1;y++){
      handle(label(String(y+1),left,height+Y.start(y),gutter,Y.size(y)),'heights',y)
      for(let x=x0;x<x1;x++){
        const a=address(y,x)
        if(covered.has(a))continue
        used.add(a)
        position(visible.get(a)??cell(y,x,a),y,x)
      }
    }
    label('',left,top,gutter)
    for(const [a,input] of visible)if(!used.has(a)){input.remove();visible.delete(a)}
    sync()
  }
  function rebuild(){
    merges=sheet().merges.map(m=>m.split(':').map(point))
    for(const input of visible.values())input.remove()
    visible.clear()
    layout();render()
  }
  function switchTo(i:number){
    index=i;rebuild();refreshMatches()
    for(const [j,b] of Array.from(tabs.children).entries())b.classList.toggle('chosen',j===i)
    go(0,0)
  }
  book.forEach((s,i)=>button(tabs,s.name,()=>switchTo(i)))
  tabs.children[0].classList.add('chosen')
  layout()
  area.onscroll=render
  const observer=new ResizeObserver(render)
  observer.observe(area)
  render()
  return {dom,top:true,destroy(){cancelResize?.();observer.disconnect();window.removeEventListener('mouseup',release)},update(u){
    if(u.docChanged&&!updating){
      const previous=sheet().merges.join()
      book=JSON.parse(u.state.doc.toString())
      refreshMatches()
      if(previous!==sheet().merges.join())rebuild()
      else {layout();render()}
    }
  }}
})
