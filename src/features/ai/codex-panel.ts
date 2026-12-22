import { Channel, invoke } from '@tauri-apps/api/core';
import type { Terminal } from '@xterm/xterm';
import type { FitAddon } from '@xterm/addon-fit';
import { confirm } from '../../shared/app-dialog';
import { getLocale, h, t } from '../../shared/i18n';
import { svgIcon } from '../../shared/icons';
import { pickOpen } from '../file-manager/file-picker';
import { terminalInputChunks } from '../terminal/terminal-model';
import './codex-panel.css';
import { CodexChat } from './codex-chat';

type Thread = { id:string; title:string; cwd:string; updatedAt:number };
type Page = { threads:Thread[]; cursor:string|null };
type Output = { type:string; data?:string; bytes?:number; code?:number; error?:string };
type Live = {
  id:string; thread:Thread; host:HTMLDivElement; term:Terminal; fit:FitAddon;
  observer:ResizeObserver; state:'opening'|'connected'|'closed'; error:string;
};
const esc=(v:string)=>v.replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]!));
const errorText=(e:unknown)=>e instanceof Error?e.message:String(e);

function projectKey(cwd:string){
  if(/^[a-z]:[\\/]|^\\\\/i.test(cwd)){
    return cwd.replace(/^\\\\\?\\UNC\\/i,'\\\\').replace(/^\\\\\?\\/,'').replaceAll('\\','/').toLowerCase().replace(/\/+$/,'');
  }
  return cwd.replace(/\/+$/,'')||'/';
}
const projectName=(cwd:string)=>cwd.split(/[\\/]/).filter(Boolean).at(-1)||cwd;

function threadTime(seconds:number){
  if(!seconds)return '';
  const date=new Date(seconds*1000),now=new Date();
  if(isNaN(date.getTime()))return '';
  if(date.toDateString()===now.toDateString())return date.toLocaleTimeString(getLocale(),{hour:'2-digit',minute:'2-digit',hour12:false});
  return date.toLocaleDateString(getLocale(),{month:'numeric',day:'numeric',year:date.getFullYear()===now.getFullYear()?undefined:'2-digit'});
}

export class CodexPanel {
  private rows:Thread[]=[];
  private cursor:string|null=null;
  private search='';
  private loading=false;
  private initialized=false;
  private error='';
  private live?:Live;
  private chat?:CodexChat;
  private get current(){return this.chat??this.live;}
  private nav:'auto'|'open'|'closed'='auto';
  private expanded=new Map<string,boolean>();
  private allProjects=false;
  private selectedProject='';
  private query='';
  private opening=false;

  constructor(private changed:()=>void,private toast:(message:string)=>void){}

  async refresh(more=false){
    if(this.loading)return;
    this.initialized=true;
    if(!more)this.query=this.search.trim();
    this.loading=true;this.error='';this.changed();
    try{
      const page=await invoke<Page>('ai_codex_threads',{cursor:more?this.cursor:null,search:this.query});
      const rows=more?[...this.rows,...page.threads]:page.threads;
      this.rows=[...new Map(rows.map(row=>[row.id,row])).values()].sort((a,b)=>b.updatedAt-a.updatedAt);
      this.cursor=page.cursor;
    }catch(e){this.error=errorText(e);}
    finally{this.loading=false;this.changed();}
  }

  private projects(){
    const groups=new Map<string,Thread[]>();
    for(const row of this.rows){
      if(!row.cwd)continue;
      const key=projectKey(row.cwd);
      if(!groups.has(key))groups.set(key,[]);
      groups.get(key)!.push(row);
    }
    return groups;
  }

  private threadRow(row:Thread,nested=false){
    const selected=this.current?.thread.id===row.id;
    const detail=[row.title,row.cwd,new Date(row.updatedAt*1000).toLocaleString(getLocale()),'#'+row.id.slice(-8)].join('\n');
    return `<div class="codex-row ${nested?'nested':''} ${selected?'selected':''}">
      <button class="codex-resume" data-action="aiw-codex-resume" data-id="${esc(row.id)}" title="${esc(detail)}" ${selected?'aria-current="true"':''} ${this.opening?'disabled':''}>
        <span><strong>${esc(row.title||row.id)}</strong>${nested?'':`<small>${esc(projectName(row.cwd))}</small>`}</span>
        <time>${esc(threadTime(row.updatedAt))}</time>
      </button>
      <button class="codex-external" data-action="aiw-codex-desktop" data-id="${esc(row.id)}" title="${h('在桌面端打开')}" aria-label="${h('在桌面端打开')}">↗</button>
    </div>`;
  }

  private projectList(groups:Map<string,Thread[]>){
    const active=this.current?projectKey(this.current.thread.cwd):this.selectedProject;
    const names=new Set<string>(),duplicates=new Set<string>();
    for(const [first] of groups.values()){
      const name=projectName(first.cwd);
      if(names.has(name))duplicates.add(name);
      names.add(name);
    }
    const projects=[...groups].filter(([key],i)=>this.allProjects||i<5||key===active);
    return projects.map(([key,rows])=>{
      const first=rows[0],name=projectName(first.cwd);
      const open=this.expanded.get(key)??(key===active);
      const label=duplicates.has(name)?first.cwd:name;
      return `<div class="codex-project ${key===active?'current':''}">
        <div class="codex-project-head">
          <button class="codex-folder" data-action="aiw-codex-project" data-id="${esc(first.id)}" aria-expanded="${open}" title="${esc(first.cwd)}">
            <i aria-hidden="true">›</i>${svgIcon('folder')}<span>${esc(label)}</span>
          </button>
          <button data-action="aiw-codex-project-new" data-id="${esc(first.id)}" title="${h('在此项目中新建对话')}" aria-label="${h('在此项目中新建对话')} · ${esc(name)}" ${this.opening?'disabled':''}>${svgIcon('add')}</button>
        </div>
        ${open?`<div class="codex-project-threads">${rows.map(r=>this.threadRow(r,true)).join('')}</div>`:''}
      </div>`;
    }).join('')+(groups.size>5?`<button class="codex-more" data-action="aiw-codex-projects">${this.allProjects?h('收起项目'):h('更多项目')}</button>`:'');
  }

  private welcome(threads:Thread[],project?:Thread){
    return `<div class="codex-home scroll-area" data-scroll-key="codex-home-${esc(project?.id??'recent')}">
      <div class="codex-home-heading"><div><h2>${project?esc(projectName(project.cwd)):h('继续对话')}</h2>
        ${project?`<small>${esc(project.cwd)}</small>`:''}</div>
        <button class="codex-new" data-action="${project?'aiw-codex-project-new':'aiw-codex-new'}" data-id="${esc(project?.id??'')}">${svgIcon('edit')}${h('新对话')}</button>
      </div>
      ${threads.slice(0,5).map(row=>`<button class="codex-preview" data-action="aiw-codex-resume" data-id="${esc(row.id)}" ${this.opening?'disabled':''}>
        <span><strong>${esc(row.title||row.id)}</strong><small class="codex-dir" title="${esc(row.cwd)}">${esc(row.cwd)}</small></span>
        <span><time>${esc(threadTime(row.updatedAt))}</time><small>#${esc(row.id.slice(-8))}</small></span>
      </button>`).join('')}
      <p>${h('在小助手中继续本机 Codex 会话，沿用 Codex 的账号和权限。请勿在两端同时发送消息。')}</p>
    </div>`;
  }

  view(){
    const live=this.current,groups=this.projects();
    const selected=groups.get(this.selectedProject);
    const toggle=`<button class="codex-toggle" data-action="aiw-codex-list" title="${h('展开或收起列表')}" aria-label="${h('展开或收起列表')}">${svgIcon('sidebar')}</button>`;
    return `<section class="ai-workspace codex-panel nav-${this.nav} ${live?'has-live':''}">
      <aside class="codex-side">
        <header><strong>Codex</strong>
          <button data-action="aiw-codex-refresh" title="${h('刷新')}" aria-label="${h('刷新')}" ${this.loading?'disabled':''}>${svgIcon('refresh')}</button>
          ${live?toggle:''}
        </header>
        <button class="codex-new" data-action="aiw-codex-new" ${this.opening?'disabled':''}>${svgIcon('edit')}${h('新对话')}</button>
        <div class="codex-search"><input id="aiw-codex-query" type="search" maxlength="200" value="${esc(this.search)}" placeholder="${h('搜索 Codex 会话')}" aria-label="${h('搜索 Codex 会话')}">
          <button data-action="aiw-codex-search" title="${h('搜索')}" aria-label="${h('搜索')}" ${this.loading?'disabled':''}><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="10" cy="10" r="7"/><path d="m15 15 6 6"/></svg></button>
        </div>
        <div class="codex-history scroll-area" data-scroll-key="codex-history-${esc(this.query)}">
          ${this.error?`<p class="tool-error" role="alert">${esc(this.error)}</p>`:''}
          ${groups.size?`<h3>${h('项目')}</h3>${this.projectList(groups)}`:''}
          <h3>${this.query?h('搜索结果'):h('最近聊天')}</h3>
          <div class="codex-recent">${this.rows.map(row=>this.threadRow(row)).join('')}</div>
          ${this.loading?`<p class="loading-state" role="status">${h('正在加载…')}</p>`:this.cursor?`<button class="codex-more" data-action="aiw-codex-more">${h('加载更多')}</button>`:!this.rows.length&&!this.error?`<p>${h('暂无记录')}</p>`:''}
        </div>
      </aside>
      <div class="codex-main">
        <header class="aiw-chat-header">${toggle}
          <div class="aiw-chat-title"><strong>${esc(live?.thread.title||'Codex')}</strong>${live?`<small title="${esc(live.thread.cwd)}">${esc(live.thread.cwd)}</small>`:''}</div>
          ${live?`<button data-action="aiw-codex-mode" ${this.opening||this.chat?.busy?'disabled':''}>${this.chat?h('终端模式'):h('聊天模式')}</button>
          <button data-action="aiw-codex-close" ${this.opening?'disabled':''}>${h('关闭会话')}</button>`:''}
        </header>
        ${this.chat?this.chat.view():this.live?`<div class="codex-mount"></div>
          <footer>${this.live.state==='closed'?esc(this.live.error||t('会话已结束')):this.live.state==='opening'?h('正在连接…'):h('使用 Codex 自身权限，输入 / 查看命令')}</footer>`:
          this.welcome(selected??this.rows,selected?.[0])}
      </div>
    </section>`;
  }

  mount(){
    if(!this.initialized){this.initialized=true;queueMicrotask(()=>void this.refresh());}
    const query=document.querySelector<HTMLInputElement>('#aiw-codex-query');
    query?.addEventListener('input',()=>this.search=query.value);
    query?.addEventListener('keydown',e=>{
      if(e.key==='Enter'&&!e.isComposing){e.preventDefault();void this.refresh();}
    });
    if(this.chat){this.chat.mount();return;}
    const mount=document.querySelector('.codex-mount'), live=this.live;
    if(!mount||!live)return;
    mount.append(live.host);
    if(live.term.element){
      live.fit.fit();
      if(live.state==='connected'&&!document.querySelector('dialog[open]'))live.term.focus();
    }
  }

  async action(action:string,id:string){
    const row=this.rows.find(r=>r.id===id);
    switch(action){
      case 'aiw-codex-search': return this.refresh();
      case 'aiw-codex-refresh': this.search='';await Promise.all([this.refresh(),this.chat?.load()]);return;
      case 'aiw-codex-more': return this.refresh(true);
      case 'aiw-codex-list': {
        const side=document.querySelector<HTMLElement>('.codex-side');
        this.nav=side?.offsetWidth?'closed':'open';
        this.changed();return;
      }
      case 'aiw-codex-projects': this.allProjects=!this.allProjects;this.changed();return;
      case 'aiw-codex-project': {
        if(!row)return;
        const key=projectKey(row.cwd);
        const active=this.current?projectKey(this.current.thread.cwd):this.selectedProject;
        const open=!(this.expanded.get(key)??(key===active));
        this.expanded.set(key,open);
        if(!this.current)this.selectedProject=open?key:'';
        this.changed();return;
      }
      case 'aiw-codex-project-new':
        if(row)await this.open({cwd:row.cwd,id:'',title:t('新对话'),updatedAt:0});
        return;
      case 'aiw-codex-desktop': if(row)await invoke('ai_codex_desktop',{id});return;
      case 'aiw-codex-close': if(!this.opening&&await this.close())await this.refresh();return;
      case 'aiw-codex-mode': {
        const thread=this.current?.thread;
        if(!thread||this.opening)return;
        if(this.chat)await this.openTerminal(thread);
        else await this.open(thread);
        return;
      }
      case 'aiw-codex-resume': if(row)await this.open(row);return;
      case 'aiw-codex-new': {
        const path=await pickOpen({purpose:'aiw-pick-workspace',directory:true});
        if(typeof path==='string')await this.open({cwd:path,id:'',title:t('新对话'),updatedAt:0});
        return;
      }
      default: return this.chat?.action(action,id);
    }
  }

  private async close(){
    if(this.chat){
      if(this.chat.busy){this.toast(t('请先停止相关任务'));return false;}
      if(this.chat.unsent&&!await confirm(t('放弃未发送的消息？'),{title:t('关闭会话'),kind:'warning'}))return false;
      this.chat=undefined;this.nav='auto';return true;
    }
    const live=this.live;
    if(!live)return true;
    if(live.state!=='closed'&&!await confirm(t('关闭会终止此处正在运行的 Codex，已保存的对话仍可继续。'),{title:t('关闭会话'),kind:'warning'}))return false;
    await invoke('terminal_close',{id:live.id});
    live.observer.disconnect();live.term.dispose();this.live=undefined;this.nav='auto';
    return true;
  }

  private async open(thread:Thread){
    if(this.opening)return;
    if(thread.id&&this.chat?.thread.id===thread.id){this.nav='auto';this.changed();return;}
    if(!await this.close())return;
    this.nav='auto';this.selectedProject=projectKey(thread.cwd);
    this.expanded.set(this.selectedProject,true);
    const chat=new CodexChat({...thread},()=>{
      if(this.chat!==chat)return;
      if(chat.thread.id&&!this.rows.some(r=>r.id===chat.thread.id))this.rows.unshift({...chat.thread,updatedAt:Date.now()/1000});
      this.changed();
    },this.toast);
    this.chat=chat;
    if(thread.id)await chat.load();else this.changed();
  }

  private async openTerminal(thread:Thread){
    if(this.opening)return;
    if(thread.id&&this.live?.thread.id===thread.id&&this.live.state!=='closed'){
      this.nav='auto';this.changed();return;
    }
    this.opening=true;
    try{
      if(!await this.close())return;
      const [{Terminal},{FitAddon}]=await Promise.all([import('@xterm/xterm'),import('@xterm/addon-fit'),import('@xterm/xterm/css/xterm.css')]);
      const id=crypto.randomUUID(),host=document.createElement('div');
      host.className='codex-terminal';
      const term=new Terminal({fontFamily:'Cascadia Mono, Consolas, monospace',fontSize:14,scrollback:6000,cursorBlink:true,
        theme:{background:'#181a22',foreground:'#e1e5ef',cursor:'#adbcff',selectionBackground:'#454d69'}});
      const fit=new FitAddon();term.loadAddon(fit);
      const observer=new ResizeObserver(()=>{if(host.isConnected)fit.fit();});
      const live:Live={id,thread,term,host,fit,observer,state:'opening',error:''};
      this.live=live;this.nav='auto';this.selectedProject=projectKey(thread.cwd);
      this.expanded.set(this.selectedProject,true);this.changed();
      term.open(host);observer.observe(host);
      if(host.isConnected)fit.fit();
      host.addEventListener('keydown',e=>e.stopPropagation());
      term.attachCustomKeyEventHandler(e=>{
        if(e.ctrlKey&&e.key.toLowerCase()==='c'&&term.hasSelection()){
          if(e.type==='keydown')void navigator.clipboard.writeText(term.getSelection()).catch(e=>this.toast(errorText(e)));
          return false;
        }
        return true;
      });
      let writes=Promise.resolve();
      term.onData(data=>{
        if(live.state==='closed')return;
        for(const piece of terminalInputChunks(data)){
          writes=writes.then(()=>invoke<void>('terminal_write',{id,data:piece})).catch(e=>{
            if(live.state==='connected')this.toast(errorText(e));
          });
        }
      });
      const resize=()=>{if(live.state==='connected')void invoke('terminal_resize',{id,cols:term.cols,rows:term.rows}).catch(()=>{});};
      term.onResize(resize);
      const onEvent=new Channel<Output>();
      onEvent.onmessage=e=>{
        if(e.type==='data'&&e.data){
          const bytes=Uint8Array.from(atob(e.data),c=>c.charCodeAt(0));
          const ack=()=>{void invoke('terminal_ack',{id,bytes:e.bytes??bytes.length}).catch(()=>{});};
          if(this.live===live)term.write(bytes,ack);else ack();
        }else if(e.type==='exit'&&this.live===live){
          live.state='closed';live.error=e.error||'';this.changed();
        }
      };
      await invoke('terminal_open',{id,codex:{threadId:thread.id||null,cwd:thread.cwd},cols:term.cols,rows:term.rows,remember:false,onEvent});
      if(live.state==='opening'){live.state='connected';resize();}
    }catch(e){
      if(this.live?.state==='opening'){this.live.state='closed';this.live.error=errorText(e);}
      this.toast(errorText(e));
    }finally{this.opening=false;this.changed();}
  }
}
