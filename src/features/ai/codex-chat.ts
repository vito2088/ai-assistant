import { Channel, invoke } from '@tauri-apps/api/core';
import { escapeHtml as esc, getLocale, h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import { pickOpen } from '../file-manager/file-picker';
import './codex-chat.css';

type Thread={id:string;title:string;cwd:string;updatedAt:number};
type Change={path:string;kind:{type:string};diff:string};
type Part={text?:string;path?:string;image?:string};
type Item={id:string;type:string;text?:string;phase?:string;content?:Part[];changes?:Change[]};
type Turn={id:string;items:Item[];startedAt:number;durationMs?:number;error?:string};
type Page={turns:Turn[];cursor:string|null};
type Approval={key:string;file:boolean;command?:string;reason?:string;cwd?:string;root?:string};
type Event={type:'session';threadId:string;model:string;effort?:string;sandbox?:string}
  |{type:'started';turnId:string}|{type:'delta';id:string;text:string}|{type:'item';item:Item}
  |{type:'activity';text:string}|{type:'steered';text:string;error?:string}
  |{type:'unsupported';name:string}|({type:'approval'}&Approval);
const errorText=(e:unknown)=>e instanceof Error?e.message:String(e);
const safeImage=(url:string)=>/^data:image\/(png|jpeg|webp);base64,[a-z0-9+/=]+$/i.test(url);
const uid=()=>crypto.randomUUID();
const time=(s:number)=>s?new Date(s*1000).toLocaleTimeString(getLocale(),{hour:'2-digit',minute:'2-digit',hour12:false}):'';

function inline(text:string){
  return esc(text).replace(/`([^`\n]+)`|\*\*([^*\n]+)\*\*/g,(_,code,bold)=>code?`<code>${code}</code>`:`<strong>${bold}</strong>`);
}
function markdown(text:string){
  return text.split(/^```[^\n]*$/gm).map((part,i)=>{
    if(i%2)return `<pre><code>${esc(part.replace(/^\n/,''))}</code></pre>`;
    return part.trim().split(/\n{2,}/).map(block=>{
      const lines=block.split('\n');
      if(lines.every(line=>/^\s*[-*]\s/.test(line)))return `<ul>${lines.map(l=>`<li>${inline(l.replace(/^\s*[-*]\s+/,''))}</li>`).join('')}</ul>`;
      return `<p>${lines.map(l=>/^#{1,5} /.test(l)?`<strong>${inline(l.replace(/^#+ /,''))}</strong>`:inline(l)).join('<br>')}</p>`;
    }).join('');
  }).join('');
}

function changesView(turn:Turn,cwd:string){
  const files=new Map<string,{plus:number;minus:number;patch:string[]}>();
  for(const change of turn.items.flatMap(i=>i.changes??[])){
    const file=files.get(change.path)??{plus:0,minus:0,patch:[]};
    const lines=change.diff.replace(/\r?\n$/,'').split(/\r?\n/);
    const whole=change.kind.type;
    for(const line of lines){
      if(whole==='add'||(whole==='update'&&line.startsWith('+')))file.plus++;
      if(whole==='delete'||(whole==='update'&&line.startsWith('-')))file.minus++;
    }
    file.patch.push(whole==='update'?change.diff:lines.map(l=>(whole==='add'?'+':'-')+l).join('\n'));
    files.set(change.path,file);
  }
  if(!files.size)return '';
  const counts=(a:number,b:number)=>`<span class="cx-count"><b>+${a}</b> <b>−${b}</b></span>`;
  const root=cwd.replaceAll('\\','/').replace(/\/+$/,'')+'/';
  let plus=0,minus=0;
  const rows=[...files].map(([path,file])=>{
    plus+=file.plus;minus+=file.minus;
    const name=path.replaceAll('\\','/');
    return `<details><summary><span title="${esc(path)}">${esc(name.startsWith(root)?name.slice(root.length):name)}</span>${counts(file.plus,file.minus)}</summary>
      <pre>${esc(file.patch.join('\n')).split('\n').map(l=>l.startsWith('+')?`<ins>${l}</ins>`:l.startsWith('-')?`<del>${l}</del>`:l).join('\n')}</pre></details>`;
  });
  return `<section class="cx-edits"><header>${svgIcon('file')}<div><strong>${h('已编辑 {0} 个文件',[files.size])}</strong>${counts(plus,minus)}</div>
    <button data-action="aiw-codex-diff" data-id="${esc(turn.id)}">${h('查看变更')}</button></header>
    ${rows.slice(0,3).join('')}${rows.length>3?`<details class="cx-more-files"><summary>${h('再显示 {0} 个文件',[rows.length-3])} ⌄</summary>${rows.slice(3).join('')}</details>`:''}</section>`;
}

function userText(text:string){
  if(text.trimStart().startsWith('# Files mentioned by the user:')&&text.includes('## My request:'))return text.slice(text.indexOf('## My request:')+14).trim();
  if(text.startsWith('<send_user_message_question_reply>')){
    try{return JSON.parse(text.split('\n')[1]).map((a:{answer:string})=>a.answer).join('\n');}catch{return text;}
  }
  return text.trim();
}

export class CodexChat{
  private turns:Turn[]=[];
  private cursor:string|null=null;
  private loading=false;
  private error='';
  private draft='';
  private images:string[]=[];
  private previews=new Map<string,string>();
  private run='';
  private ready=false;
  private activity='';
  private model='';
  private sandbox='';
  private approvals:Approval[]=[];
  private pending='';
  private timer?:number;
  private scrollTop?:number;
  private details=new Set<string>();
  private focus=true;
  constructor(public thread:Thread,private changed:()=>void,private toast:(s:string)=>void){}
  get busy(){return !!this.run;}
  get unsent(){return !!this.draft.trim()||!!this.images.length;}
  private element(){return document.querySelector<HTMLElement>('.cx-chat');}
  async load(more=false){
    if(!this.thread.id||this.loading||this.busy)return;
    this.loading=true;this.error='';this.changed();
    try{
      const page=await invoke<Page>('ai_codex_history',{id:this.thread.id,cursor:more?this.cursor:null});
      const scroll=this.element()?.querySelector('.cx-log');
      const offset=more&&scroll?scroll.scrollHeight-scroll.scrollTop:0;
      this.turns=more?[...page.turns,...this.turns]:page.turns;
      this.cursor=page.cursor;
      this.scrollTop=undefined;
      this.loading=false;this.changed();
      const next=this.element()?.querySelector('.cx-log');
      if(offset&&next)next.scrollTop=next.scrollHeight-offset;
    }catch(e){this.error=errorText(e);this.loading=false;this.changed();}
  }

  private image(part:Part){
    const url=part.image||(part.path&&this.previews.get(part.path));
    if(url&&safeImage(url))return `<img loading="lazy" alt="${h('图片')}" src="${url}">`;
    if(part.path)return `<span class="cx-attachment" data-preview="${esc(part.path)}">${esc(part.path.split(/[\\/]/).at(-1)??'')}</span>`;
    return '';
  }

  private turnView(turn:Turn){
    let body='',progress:string[]=[];
    const flush=()=>{
      if(progress.length)body+=`<details class="cx-steps"><summary>${h('执行记录')}${turn.durationMs?' · '+Math.round(turn.durationMs/1000)+'s':''}</summary>${progress.join('')}</details>`;
      progress=[];
    };
    for(const item of turn.items){
      if(item.type==='userMessage'){
        flush();
        const parts=item.content??[],text=parts.map(p=>userText(p.text??'')).join('\n').trim();
        body+=`<div class="cx-user">${parts.map(p=>this.image(p)).join('')}${text?`<div>${esc(text)}</div>`:''}</div>`;
      }else if(item.text){
        if(item.phase==='commentary'&&turn!==this.activeTurn())progress.push(markdown(item.text));
        else{
          flush();
          body+=`<div class="cx-answer ${item.phase==='commentary'?'cx-progress':''}">${markdown(item.text)}</div>`;
        }
      }
    }
    flush();
    const copy=turn.items.filter(i=>i.type==='agentMessage'&&i.text).at(-1);
    return `${body}${changesView(turn,this.thread.cwd)}
      ${turn.error?`<p class="tool-error" role="alert">${esc(turn.error)}</p>`:''}
      <div class="cx-meta">${copy?`<button title="${h('复制')}" aria-label="${h('复制')}" data-action="aiw-codex-copy" data-id="${esc(turn.id)}">${svgIcon('copy')}</button>`:''}<time>${time(turn.startedAt+(turn.durationMs??0)/1000)}</time></div>`;
  }
  private activeTurn(){return this.busy?this.turns.at(-1):undefined;}

  view(){
    const stop=this.busy?`<button data-action="aiw-codex-stop" title="${h('停止')}" aria-label="${h('停止')}">■</button>`:'';
    return `<section class="cx-chat">
      <div class="cx-log"><div class="cx-content">
        ${this.loading?`<p class="loading-state" role="status">${h('正在加载…')}</p>`:this.cursor?`<button data-action="aiw-codex-older">${h('加载更早消息')}</button>`:''}
        ${!this.loading&&!this.thread.id&&!this.turns.length?`<div class="cx-start">${svgIcon('code')}<h2>${h('新对话')}</h2><small>${esc(this.thread.cwd)}</small></div>`:''}
        ${this.turns.map(turn=>`<article data-turn="${esc(turn.id)}">${this.turnView(turn)}</article>`).join('')}
        ${this.error?`<p class="tool-error" role="alert">${esc(this.error)}</p>`:''}
        ${this.busy?`<div class="cx-status" role="status">${esc(this.activity||t('正在执行…'))}</div>`:''}
      </div></div>
      <div class="cx-compose">
        ${this.approvals.map(a=>`<div class="cx-confirm"><strong>${h('需要你的确认')} · ${a.file?h('文件变更'):h('执行命令')}</strong>
          <pre>${esc([a.reason,a.command,a.cwd,a.root].filter(Boolean).join('\n'))}</pre>
          <button data-action="aiw-codex-allow" data-id="${esc(a.key)}">${h('允许本次')}</button>
          <button data-action="aiw-codex-deny" data-id="${esc(a.key)}">${h('拒绝')}</button></div>`).join('')}
        ${this.images.map((url,i)=>`<button class="cx-image" data-action="aiw-codex-remove" data-id="${i}" title="${h('移除图片')}"><img src="${url}" alt=""> ×</button>`).join('')}
        <textarea id="cx-input" rows="2" maxlength="24000" placeholder="${this.busy?h('补充要求…'):h('给 Codex 发消息…')}" aria-label="${h('AI 消息')}">${esc(this.draft)}</textarea>
        <div class="cx-tools">
          <button data-action="aiw-codex-attach" title="${h('添加图片')}" aria-label="${h('添加图片')}" ${this.busy?'disabled':''}>${svgIcon('add')}</button>
          <small>${esc(this.sandbox||t('跟随原程序'))}</small><span>${esc(this.model||'Codex')}</span>${stop}
          <button class="cx-send" data-action="aiw-codex-send" title="${h('发送')}" aria-label="${h('发送')}" ${this.loading||(this.busy&&(!this.ready||this.pending))?'disabled':''}>${svgIcon('arrow-up')}</button>
        </div>
      </div></section>`;
  }

  mount(){
    const root=this.element(),input=root?.querySelector<HTMLTextAreaElement>('#cx-input');
    if(!root||!input)return;
    const log=root.querySelector<HTMLElement>('.cx-log')!;
    // Undefined means the user is following the latest message. Late image
    // decoding should preserve that position without pulling a reader down.
    const follow=()=>{if(this.scrollTop===undefined)log.scrollTop=log.scrollHeight;};
    log.addEventListener('scroll',()=>{
      if(!log.isConnected||!log.clientHeight)return;
      this.scrollTop=log.scrollHeight-log.scrollTop-log.clientHeight<35?undefined:log.scrollTop;
    });
    log.addEventListener('load',follow,true);
    this.bindDetails(log);
    log.scrollTop=this.scrollTop??log.scrollHeight;
    if(this.focus&&!this.loading){input.focus({preventScroll:true});this.focus=false;}
    input.addEventListener('input',()=>this.draft=input.value);
    input.addEventListener('keydown',e=>{
      if(e.key==='Enter'&&!e.shiftKey&&!e.isComposing){e.preventDefault();void this.send();}
    });
    input.addEventListener('paste',e=>{
      const image=e.clipboardData?.files[0];
      if(!image||this.busy||!image.type.startsWith('image/'))return;
      e.preventDefault();
      if(image.size>8*1024*1024){this.toast(t('剪贴板图片太大，请缩小后再粘贴'));return;}
      const reader=new FileReader();
      reader.onload=()=>this.addImage(String(reader.result));
      reader.readAsDataURL(image);
    });
    for(const el of Array.from(log.querySelectorAll<HTMLElement>('[data-preview]'))){
      const path=el.dataset.preview!;
      if(!/(?:^|[\\/])codex-clipboard-[0-9a-f-]+\.(png|jpe?g|webp)$/i.test(path)||!(/^[a-z]:[\\/]|^\//i.test(path)))continue;
      if(this.previews.has(path)||this.previews.size>=12)continue;
      this.previews.set(path,'');
      void invoke<string>('ai_image',{path}).then(url=>{
        if(!safeImage(url))return;
        this.previews.set(path,url);
        for(const node of Array.from(this.element()?.querySelectorAll<HTMLElement>('[data-preview]')??[])){
          if(node.dataset.preview===path)node.outerHTML=this.image({image:url});
        }
      }).catch(()=>{});
    }
  }

  private bindDetails(root:Element){
    root.querySelectorAll('article').forEach(article=>{
      article.querySelectorAll('details').forEach((detail,i)=>{
        const key=article.dataset.turn+'-'+i;
        detail.open=this.details.has(key);
        detail.ontoggle=()=>{if(detail.open)this.details.add(key);else this.details.delete(key);};
      });
    });
  }
  private addImage(url:string){
    if(this.busy)return;
    if(this.images.length>=4){this.toast(t('最多引用四份资料'));return;}
    if(!safeImage(url)){this.toast(t('无法读取剪贴板图片'));return;}
    this.images.push(url);this.focus=true;this.changed();
  }

  async action(action:string,id:string){
    if(action==='aiw-codex-send')await this.send();
    if(action==='aiw-codex-older')await this.load(true);
    if(action==='aiw-codex-stop'&&this.run)await this.control({type:'stop'});
    if(action==='aiw-codex-attach'&&!this.busy){
      const path=await pickOpen({purpose:'ai-workspace-image',filters:[{name:'Image',extensions:['png','jpg','jpeg','webp']}]});
      if(typeof path==='string')this.addImage(await invoke<string>('ai_image',{path}));
    }
    if(action==='aiw-codex-remove'){this.images.splice(Number(id),1);this.changed();}
    if(action==='aiw-codex-allow'||action==='aiw-codex-deny'){
      if(!this.approvals.some(a=>a.key===id))return;
      await this.control({type:'decide',key:id,allow:action==='aiw-codex-allow'});
      this.approvals=this.approvals.filter(a=>a.key!==id);this.changed();
    }
    if(action==='aiw-codex-copy'){
      const item=this.turns.find(turn=>turn.id===id)?.items.filter(i=>i.type==='agentMessage'&&i.text).at(-1);
      if(item?.text)await navigator.clipboard.writeText(item.text);
    }
    if(action==='aiw-codex-diff'){
      const article=Array.from(this.element()?.querySelectorAll('article')??[]).find(a=>a.dataset.turn===id);
      const files=article?.querySelectorAll('.cx-edits details')??[];
      const expand=Array.from(files).some(d=>!(d as HTMLDetailsElement).open);
      files.forEach(d=>(d as HTMLDetailsElement).open=expand);
    }
  }

  private control(control:object){return invoke('ai_codex_control',{id:this.run,control});}

  private draw(){
    if(this.timer!==undefined)return;
    this.timer=window.setTimeout(()=>{
      this.timer=undefined;
      const turn=this.activeTurn(),log=this.element()?.querySelector<HTMLElement>('.cx-log');
      const article=log?.querySelector('article:last-of-type');
      if(!turn||!log||!article)return;
      const pinned=this.scrollTop===undefined;
      article.innerHTML=this.turnView(turn);
      const status=log.querySelector('.cx-status');
      if(status)status.textContent=this.activity||t('正在执行…');
      if(pinned)log.scrollTop=log.scrollHeight;
    },80);
  }

  private event(e:Event,turn:Turn){
    if(e.type==='session'){
      this.thread.id=e.threadId;
      this.model=[e.model,e.effort].filter(Boolean).join(' · ');
      this.sandbox=e.sandbox==='dangerFullAccess'?t('完全访问'):e.sandbox==='workspaceWrite'?t('项目内操作'):e.sandbox==='readOnly'?t('只读分析'):'';
      this.changed();return;
    }
    if(e.type==='started'){this.ready=true;turn.id=e.turnId;this.changed();return;}
    if(e.type==='approval'){this.approvals.push(e);this.changed();return;}
    if(e.type==='unsupported'){this.toast(t('请在桌面端处理此请求')+' '+e.name);return;}
    if(e.type==='steered'){
      this.pending='';
      if(e.error){this.draft=e.text+' '+this.draft;this.toast(e.error);}
      else turn.items.push({type:'userMessage',id:uid(),content:[{text:e.text}]});
      this.changed();return;
    }
    if(e.type==='activity')this.activity=e.text;
    if(e.type==='delta'){
      let item=turn.items.find(i=>i.id===e.id);
      if(!item){item={id:e.id,type:'agentMessage',text:''};turn.items.push(item);}
      item.text=(item.text??'')+e.text;this.activity='';
    }
    if(e.type==='item'){
      const index=turn.items.findIndex(i=>i.id===e.item.id);
      if(index<0)turn.items.push(e.item);else turn.items[index]=e.item;
      this.activity='';
    }
    this.draw();
  }

  private async send(){
    if(this.loading||this.pending)return;
    const text=this.draft.trim()||(this.images.length?t('请分析这份资料。'):'');
    if(!text)return;
    if(this.busy){
      if(!this.ready)return;
      this.pending=text;this.draft='';this.focus=true;this.changed();
      try{await this.control({type:'steer',text});}
      catch(e){if(this.pending){this.draft=text+' '+this.draft;this.pending='';this.changed();}this.toast(errorText(e));}
      return;
    }
    const threadId=this.thread.id||null,images=this.images,run=uid();
    const turn:Turn={id:run,startedAt:Date.now()/1000,items:[{id:uid(),type:'userMessage',content:[{text},...images.map(image=>({image}))]}]};
    const onEvent=new Channel<Event>();
    onEvent.onmessage=e=>{if(this.run===run)this.event(e,turn);};
    if(!threadId)this.thread.title=text.slice(0,60);
    this.turns.push(turn);this.draft='';this.images=[];this.run=run;this.activity='';
    this.scrollTop=undefined;this.focus=true;this.changed();
    try{
      await invoke('ai_codex_run',{id:run,message:{threadId,cwd:this.thread.cwd,text,images},onEvent});
    }catch(e){
      turn.error=errorText(e);
      if(!this.ready&&!this.draft){this.draft=text;this.images=images;}
    }finally{
      if(this.pending){this.draft=this.pending+' '+this.draft;this.pending='';}
      clearTimeout(this.timer);this.timer=undefined;
      turn.durationMs=Date.now()-turn.startedAt*1000;
      this.run='';this.ready=false;this.approvals=[];this.changed();
    }
  }
}
