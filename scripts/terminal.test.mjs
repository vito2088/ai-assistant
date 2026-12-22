import {readFile} from 'node:fs/promises';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {webcrypto} from 'node:crypto';
import ts from 'typescript';
import {parseHTML} from 'linkedom';
import xterm from '@xterm/xterm';

function module(source,bindings={}){const exports={};vm.runInNewContext(ts.transpileModule(source,{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText,{exports,...bindings});return exports;}
const model=module(await readFile(new URL('../src/features/terminal/terminal-model.ts',import.meta.url),'utf8'));
const completion=module(await readFile(new URL('../src/features/terminal/cmd-completion.ts',import.meta.url),'utf8'));
const source=await readFile(new URL('../src/features/terminal/terminal.ts',import.meta.url),'utf8');
const tick=()=>new Promise(resolve=>setTimeout(resolve,0));
function fixture(handler=async()=>undefined,accept=false){
  const {window,document}=parseHTML('<html><body><div id="terminal-workspace-mount"></div></body></html>');
  window.innerWidth=880;window.innerHeight=620;
  window.HTMLElement.prototype.showModal=function(){this.open=true;};window.HTMLElement.prototype.close=function(){this.open=false;};
  window.HTMLElement.prototype.getBoundingClientRect=function(){return {left:0,top:0,right:174,bottom:144,width:174,height:144};};
  const calls=[];const messages=[];const terminals=[];
  class Terminal {
    constructor(options){this.options=options;this.cols=80;this.rows=24;this.focusCalls=0;this.osc=new Map();this.parser={registerOscHandler:(id,callback)=>this.osc.set(id,callback)};terminals.push(this);}
    loadAddon(){}onData(callback){this.input=callback;}onResize(){}clear(){}dispose(){}writeln(){}
    attachCustomKeyEventHandler(callback){this.keyHandler=callback;}
    open(host){this.element=document.createElement('div');this.element.className='xterm';host.append(this.element);}
    focus(){this.focusCalls++;}
    write(_data,done){done?.();}
  }
  const invoke=async(name,args)=>{calls.push({name,args});const result=await handler(name,args);if(name==='terminal_load'&&result===undefined)return {profiles:[],preferences:model.defaultTerminalPreferences,shells:['powershell','cmd']};if(name==='terminal_open'&&result===undefined)return {cwd:'C:/fixture'};return result;};
  const escape=s=>String(s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
  const {TerminalWorkspace}=module(source,{document,window,URL,atob,HTMLInputElement:window.HTMLInputElement,HTMLTextAreaElement:window.HTMLTextAreaElement,requestAnimationFrame:()=>1,cancelAnimationFrame:()=>{},ResizeObserver:class {observe(){}disconnect(){}},crypto:webcrypto,setTimeout,clearTimeout,require:name=>{
    if(name==='./terminal-model')return model;
    if(name==='./cmd-completion')return completion;
    if(name==='@xterm/xterm')return {Terminal};
    if(name==='@xterm/addon-fit')return {FitAddon:class {fit(){}}};
    if(name==='@tauri-apps/api/core')return {invoke,Channel:class {onmessage=()=>{};}};
    if(name==='@tauri-apps/plugin-dialog')return {open:async()=>null,save:async()=>null};
    if(name==='../../shared/app-dialog')return {confirm:async()=>accept};
    if(name==='../../shared/i18n')return {t:(s,args=[])=>s.replace(/\{(\d+)\}/g,(match,n)=>args[n]??match),h:escape,getLocale:()=> 'zh-CN'};return {};
  }});
  const workspace=new TerminalWorkspace(text=>messages.push(text),()=>{},()=>{});
  return {workspace,document,window,calls,messages,terminals,invoke,Terminal};
}

const codexSource=await readFile(new URL('../src/features/ai/codex-panel.ts',import.meta.url),'utf8');
const chatSource=await readFile(new URL('../src/features/ai/codex-chat.ts',import.meta.url),'utf8');
function codexFixture(getPage,handler=()=>undefined){
  const f=fixture(async (name,args)=>name==='ai_codex_threads'?getPage(args):handler(name,args)??(name==='ai_codex_history'?{turns:[],cursor:null}:undefined));
  const {document}=f;
  f.approved=false;
  const bindings={document,window:f.window,setTimeout,clearTimeout,crypto:webcrypto,atob,ResizeObserver:class{observe(){}disconnect(){}},require:name=>{
    if(name==='./codex-chat')return module(chatSource,bindings);
    if(name==='@tauri-apps/api/core')return {invoke:f.invoke,Channel:class{}};
    if(name==='@xterm/xterm')return {Terminal:f.Terminal};
    if(name==='@xterm/addon-fit')return {FitAddon:class{fit(){}}};
    if(name==='../terminal/terminal-model')return model;
    if(name==='../../shared/app-dialog')return {confirm:async()=>f.approved};
    if(name==='../../shared/icons')return {svgIcon:()=>''};
    if(name==='../../shared/i18n')return {t:s=>s,h:(s,a)=>s.replace('{0}',a?.[0]??''),getLocale:()=>'zh-CN',escapeHtml:s=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')};
    return {};
  }};
  const {CodexPanel}=module(codexSource,bindings);
  const panel=new CodexPanel(()=>{document.body.innerHTML=panel.view();panel.mount();},e=>assert.fail(e));
  f.panel=panel;
  return f;
}
test('Codex restores a selected thread in its original directory and keeps one live PTY across views',async()=>{
  const id=webcrypto.randomUUID(),cwd='D:/测试 project & files';
  const f=codexFixture(()=>({threads:[{id,title:'<b>chat</b>',cwd,updatedAt:123}],cursor:null}));
  const {panel,document,calls,terminals}=f;
  await panel.refresh();
  assert.equal(document.querySelector('.codex-row strong').textContent,'<b>chat</b>');
  assert.equal(document.querySelector('.codex-dir').textContent,cwd);
  assert.ok(document.querySelector('.codex-preview').textContent.includes('#'+id.slice(-8)));
  await panel.action('aiw-codex-resume','unknown');
  assert.equal(terminals.length,0);
  await panel.action('aiw-codex-resume',id);
  assert.ok(document.querySelector('#cx-input'));
  assert.equal(terminals.length,0);
  await panel.action('aiw-codex-mode');
  const session=calls.find(c=>c.name==='terminal_open').args;
  assert.equal(session.codex.threadId,id);assert.equal(session.codex.cwd,cwd);
  assert.ok(terminals[0].focusCalls);
  await panel.action('aiw-codex-list');
  await panel.action('aiw-codex-list');
  assert.equal(terminals.length,1);
  assert.ok(document.querySelector('.codex-terminal .xterm'));
  terminals[0].input('继续\r');await tick();
  assert.equal(calls.find(c=>c.name==='terminal_write').args.data,'继续\r');
  session.onEvent.onmessage({type:'data',data:btoa('OK')});
  assert.equal(calls.find(c=>c.name==='terminal_ack').args.bytes,2);
  await panel.action('aiw-codex-close');
  assert.equal(calls.some(c=>c.name==='terminal_close'),false);
  f.approved=true;await panel.action('aiw-codex-close');
  assert.equal(calls.find(c=>c.name==='terminal_close').args.id,session.id);
  await panel.action('aiw-codex-desktop',id);
  assert.equal(calls.at(-1).args.id,id);
  assert.equal(calls.at(-1).name,'ai_codex_desktop');
});

test('Codex sidebar groups by full directory, orders recent chats and starts a project chat in place',async()=>{
  const newest={id:'a',title:'current',updatedAt:100,cwd:'D:/one/app'};
  const other={id:'b',title:'other',updatedAt:80,cwd:'D:/two/app'};
  const older={id:'c',title:'earlier',updatedAt:60,cwd:'d:\\ONE\\app\\'};
  const f=codexFixture(({cursor,search})=>search?{threads:[other],cursor:null}:cursor?
    {threads:[older,other],cursor:null}:{threads:[other,newest],cursor:'next'});
  const {document,panel,calls}=f;
  const labels=selector=>[...document.querySelectorAll(selector)].map(n=>n.textContent);
  await panel.refresh();
  assert.deepEqual(labels('.codex-folder span'),['D:/one/app','D:/two/app']);
  await panel.action('aiw-codex-project','a');
  await panel.action('aiw-codex-more');
  assert.deepEqual(labels('.codex-project-threads strong'),['current','earlier']);
  assert.deepEqual(labels('.codex-recent strong'),['current','other','earlier']);
  assert.equal(f.terminals.length,0);
  await panel.action('aiw-codex-project-new','a');
  assert.equal(document.querySelector('.cx-start small').textContent,newest.cwd);
  assert.equal(calls.some(c=>c.name==='terminal_open'),false);
  const query=document.querySelector('#aiw-codex-query');
  query.value='other';query.dispatchEvent(new f.window.Event('input'));
  await panel.action('aiw-codex-search');
  assert.deepEqual(labels('.codex-recent strong'),['other']);
  assert.equal(document.querySelector('.codex-folder').title,other.cwd);
  assert.equal(calls.some(c=>c.name==='terminal_close'),false);
  assert.ok(document.querySelector('#cx-input'));
});

test('Codex chat displays history, safe edits, streaming, approvals and steering on the original thread',async()=>{
  const row={id:'chat',title:'Project chat',cwd:'D:/app',updatedAt:100};
  let finish;
  const f=codexFixture(()=>({threads:[row],cursor:null}),(name,args)=>{
    if(name==='ai_codex_history')return {turns:[{id:'t',startedAt:123,items:[
      {type:'userMessage',content:[{text:'<script>bad()</script>'}]},
      {type:'agentMessage',text:'**answer**'},
      {type:'fileChange',changes:[{path:'D:/app/a.js',kind:{type:'update'},diff:'@@\n-before\n+after\n+<img src=x>'}]}
    ]}],cursor:null};
    if(name==='ai_codex_run')return new Promise(resolve=>finish=resolve);
  });
  const {panel,document,calls}=f;
  await panel.refresh();await panel.action('aiw-codex-resume','chat');
  assert.equal(document.querySelector('.cx-answer strong').textContent,'answer');
  assert.equal(document.querySelector('.cx-user').textContent,'<script>bad()</script>');
  assert.equal(document.querySelector('.cx-edits .cx-count').textContent,'+2 −1');
  assert.equal(document.querySelector('.cx-chat img,.cx-chat script'),null);
  await panel.action('aiw-codex-diff','t');
  assert.equal(document.querySelector('.cx-edits details').open,true);
  const input=text=>{const el=document.querySelector('#cx-input');el.value=text;el.dispatchEvent(new f.window.Event('input'));};
  input('continue');const result=panel.action('aiw-codex-send');
  const {message,onEvent}=calls.find(c=>c.name==='ai_codex_run').args;
  assert.equal(message.threadId,'chat');assert.equal(message.text,'continue');
  onEvent.onmessage({type:'started',turnId:'new'});
  onEvent.onmessage({type:'delta',id:'m',text:'live text'});
  await new Promise(resolve=>setTimeout(resolve,120));
  assert.ok(document.querySelector('.cx-log').textContent.includes('live text'));
  onEvent.onmessage({type:'approval',key:'a',command:'test'});
  await panel.action('aiw-codex-deny','a');
  assert.equal(calls.at(-1).args.control.allow,false);
  input('more');await panel.action('aiw-codex-send');
  assert.equal(calls.at(-1).args.control.type,'steer');
  onEvent.onmessage({type:'steered',text:'more'});
  onEvent.onmessage({type:'item',item:{type:'agentMessage',id:'m',text:'final'}});
  finish();await result;
  assert.equal(document.querySelectorAll('.cx-answer').length,2);
  assert.ok(document.querySelector('.cx-log').textContent.includes('final'));
  assert.equal(calls.some(c=>c.name==='terminal_open'),false);
});

test('remote filenames cannot traverse and preferences repair invalid persisted values',()=>{
  for(const name of ['..','../a','a/b','a\\b','a\nb',''])assert.throws(()=>model.remoteJoin('/srv',name));
  assert.equal(model.remoteJoin('/','a.txt'),'/a.txt');assert.equal(model.remoteParent('/srv/demo/'),'/srv');
  assert.equal(JSON.stringify(model.terminalPreferences({fontSize:100,scrollback:-1,theme:'broken'})),JSON.stringify(model.defaultTerminalPreferences));
  const unicode='a'.repeat(8191)+'😀中'.repeat(9000);const chunks=[...model.terminalInputChunks(unicode)];assert.equal(chunks.join(''),unicode);for(const chunk of chunks){assert.ok(Buffer.byteLength(chunk)<=65536);assert.equal(Buffer.from(chunk).toString(),chunk);}
});

test('one submit replaces the saved connection with a single active row and repeated submit while pending never duplicates it',async()=>{
  let complete;const f=fixture(async(name,args)=>{if(name==='terminal_save_profile')return new Promise(resolve=>{complete=()=>resolve({...args.value,id:'saved-profile'});});});
  await f.workspace.initialize();f.workspace.afterRender();
  f.document.querySelector('[data-term-action=new-local]').click();
  const input=f.document.querySelector('dialog input[name=name]');input.value='本地测试';input.dispatchEvent(new f.window.Event('input',{bubbles:true}));
  const form=f.document.querySelector('dialog form');form.dispatchEvent(new f.window.Event('submit',{bubbles:true,cancelable:true}));form.dispatchEvent(new f.window.Event('submit',{bubbles:true,cancelable:true}));
  assert.equal(f.calls.filter(c=>c.name==='terminal_save_profile').length,1);assert.equal(f.calls.at(-1).args.value.name,'本地测试');
  complete();await tick();assert.equal(f.document.querySelector('dialog'),null);assert.match(f.document.querySelector('.term-profile-list').textContent,/本地测试/);
  const opened=f.calls.filter(c=>c.name==='terminal_open');assert.equal(opened.length,1);assert.equal(opened[0].args.profileId,'saved-profile');assert.equal(f.workspace.current,opened[0].args.id);assert.equal(f.workspace.sessions[0].status,'connected');assert.ok(f.terminals[0].focusCalls>0);
  assert.equal(f.document.querySelector('.term-profile-name').dataset.termAction,'select');
  assert.equal(f.document.querySelectorAll('.term-profile-row').length,1);
  assert.equal(f.document.querySelector('.term-session-list'),null);
  assert.equal(f.document.querySelector('[data-term-action=edit-profile]'),null);
  const selected=f.document.querySelector('[data-term-kind=local] > .term-session-row.selected');assert.equal(selected.querySelector('button').dataset.id,opened[0].args.id);assert.equal(selected.querySelector('button').getAttribute('aria-current'),'page');assert.match(selected.textContent,/已连接/);
});

test('the project shortcut opens a temporary CMD session in the in-app terminal',async()=>{
  const f=fixture(async(name,args)=>{
    if(name==='terminal_load')return {
      profiles:[{...model.newTerminalProfile('local'),id:'saved',name:'PowerShell'}],
      preferences:model.defaultTerminalPreferences,shells:['powershell','cmd'],
    };
    if(name==='terminal_open'&&args.projectId===7)return {cwd:'D:/work/project with spaces'};
  });
  f.workspace.afterRender();
  await f.workspace.openProject({id:7,name:'项目调试',target:'D:/work/project with spaces'});
  const opened=f.calls.filter(call=>call.name==='terminal_open');
  assert.equal(opened.length,1);
  assert.equal(opened[0].args.projectId,7);
  assert.equal(opened[0].args.profileId,undefined);
  assert.equal(f.calls.some(call=>call.name==='terminal_save_profile'),false);
  assert.equal(f.workspace.sessions[0].profile.shell,'cmd');
  assert.equal(f.workspace.current,opened[0].args.id);
  assert.match(f.document.querySelector('[data-term-kind=local] .term-session-row.selected').textContent,/项目调试/);
  assert.doesNotMatch(f.document.querySelector('.term-profile-list').textContent,/PowerShell/);
  assert.equal(f.document.querySelector('[data-term-kind=local] .term-group-label span').textContent,'1');
  assert.equal(f.document.querySelector('[data-term-kind=ssh] .term-session-row'),null);
  assert.match(f.document.querySelector('.term-footer').textContent,/D:\/work\/project with spaces/);
  assert.ok(f.terminals[0].focusCalls>0);
});

test('the terminal Git summary follows the shell directory without remounting its terminal',async()=>{
  const status=(name,staged,unstaged,untracked)=>({head:{name,detached:false},staged,unstaged,untracked,conflicts:0});
  const f=fixture(async(name,args)=>{
    if(name==='terminal_open')return {cwd:'D:/work/project'};
    if(name==='terminal_git_status')return args.cwd==='D:/work/project'?status('feature/edit',1,2,3):null;
  });
  f.workspace.afterRender();
  await f.workspace.openProject({id:7,name:'项目',target:'D:/work/project'});
  const terminal=f.terminals[0];
  await new Promise(resolve=>setTimeout(resolve,280));
  assert.match(f.document.querySelector('.term-git-strip').textContent,/feature\/edit/);
  assert.match(f.document.querySelector('.term-git-strip').textContent,/已暂存/);
  assert.equal(f.calls.find(call=>call.name==='terminal_git_status').args.cwd,'D:/work/project');

  terminal.osc.get(7)('file:///D:/work/elsewhere');
  await new Promise(resolve=>setTimeout(resolve,280));
  assert.equal(f.document.querySelector('.term-git-strip'),null);
  assert.match(f.document.querySelector('.term-footer').textContent,/D:\/work\/elsewhere/);
  assert.equal(f.calls.filter(call=>call.name==='terminal_git_status').at(-1).args.cwd,'D:/work/elsewhere');
  assert.equal(f.document.querySelector('.xterm'),terminal.element);
});

test('any command refreshes Git without output, then rechecks delayed output even without OSC',async()=>{
  let events,staged=1;
  const f=fixture(async(name,args)=>{
    if(name==='terminal_open'){events=args.onEvent;return {cwd:'D:/work/project'};}
    if(name==='terminal_git_status')return {head:{name:staged>1?'updated':'main',detached:false},staged,unstaged:0,untracked:0,conflicts:0};
  });
  const delay=()=>new Promise(resolve=>setTimeout(resolve,280));
  const gitCalls=()=>f.calls.filter(call=>call.name==='terminal_git_status').length;
  const output=text=>events.onmessage({type:'data',data:Buffer.from(text).toString('base64')});
  f.workspace.afterRender();
  await f.workspace.openProject({id:7,name:'项目',target:'D:/work/project'});
  await delay();
  const terminal=f.terminals[0];
  terminal.input('build.cmd');
  output('build.cmd');
  assert.equal(gitCalls(),1);
  terminal.input('\r');
  await delay();
  assert.equal(gitCalls(),2);

  staged=2;
  output('\r\n');
  output('D:\\work\\project>');
  await delay();
  assert.equal(gitCalls(),3);
  assert.match(f.document.querySelector('.term-git-strip').textContent,/updated/);

  terminal.input('g');
  output('g');
  await delay();
  assert.equal(gitCalls(),3);
});

test('a returned prompt refreshes Git immediately and coalesces changes while the previous read runs',async()=>{
  let reads=0,finish;
  const summary=name=>({head:{name,detached:false},staged:0,unstaged:0,untracked:0,conflicts:0});
  const f=fixture(async name=>{
    if(name==='terminal_git_status'){
      if(++reads===1)return new Promise(resolve=>finish=resolve);
      return summary('after');
    }
  });
  f.workspace.afterRender();
  await f.workspace.openProject({id:7,name:'项目',target:'D:/work'});
  const term=f.terminals[0];
  term.osc.get(7)('D:/work');
  await tick();
  assert.equal(reads,1);
  term.input('build.cmd\r');
  term.osc.get(7)('D:/work');
  term.osc.get(7)('D:/work');
  await tick();
  assert.equal(reads,1);
  finish(summary('before'));
  await new Promise(resolve=>setTimeout(resolve,150));
  assert.equal(reads,2);
  assert.match(f.document.querySelector('.term-git-strip').textContent,/after/);
});

function showPrompt(terminal,text,cursor=text.length){
  const lines=text.split('\n');
  terminal.buffer={active:{type:'normal',baseY:0,cursorY:lines.length-1,cursorX:cursor-text.lastIndexOf('\n')-1,
    getLine:y=>({isWrapped:y>0,translateToString:(trim,start,end)=>lines[y].slice(start,end)})}};
}
function pressTab(terminal,modifiers={}){
  return terminal.keyHandler({type:'keydown',key:'Tab',preventDefault(){},...modifiers});
}

test('xterm reads Git completion from a wrapped colored CMD prompt with a Chinese directory',async()=>{
  const terminal=new xterm.Terminal({cols:32,rows:8});
  try{
    const edits=[];
    const git=new completion.CmdGitCompletion(terminal,async cwd=>{
      assert.equal(cwd,'D:\\project\\前端');
      return [{name:'origin/feature/docs',remote:true},{name:'feature/local',remote:false}];
    },data=>edits.push(data));
    await new Promise(resolve=>terminal.write('\x1b[95mCMD \x1b[96mD:\\project\\前端 \x1b[92m> \x1b[mgit pull origin feat',resolve));
    assert.equal(git.tab(),true);
    await tick();
    assert.deepEqual(edits,['ure/docs ']);
    await new Promise(resolve=>terminal.write('\x1b[?1049h',resolve));
    assert.equal(git.tab(),false);
  }finally{terminal.dispose();}
});

test('CMD Git Tab cycles commands and branch names without running the command or capturing path completion',async()=>{
  const f=fixture(async(name,args)=>{
    if(name==='terminal_git_branches'){
      assert.equal(args.cwd,'D:\\work space');
      return [{name:'dev&echo',remote:false},{name:'dev',remote:false},{name:'origin/develop',remote:true}];
    }
  });
  f.workspace.afterRender();
  await f.workspace.openProject({id:7,name:'项目',target:'D:/work space'});
  const term=f.terminals[0],prompt='CMD D:\\work space > ';
  const writes=()=>f.calls.filter(c=>c.name==='terminal_write').map(c=>c.args.data);
  showPrompt(term,prompt+'git st');
  assert.equal(pressTab(term,{shiftKey:true}),true);
  assert.equal(pressTab(term),false);
  await tick();
  assert.deepEqual(writes(),['atus']);
  showPrompt(term,prompt+'git status');
  pressTab(term);
  await tick();
  assert.equal(writes().at(-1),'\x7f\x7f\x7fsh');
  showPrompt(term,prompt+'git swit\nch de');
  assert.equal(pressTab(term),false);
  await tick();
  assert.equal(writes().at(-1),'v');
  showPrompt(term,prompt+'git switch dev');
  pressTab(term);
  await tick();
  assert.equal(writes().at(-1),'elop');
  assert.equal(f.calls.filter(c=>c.name==='terminal_git_branches').length,1);
  for(const input of ['dir ','git add src','git checkout -- src','echo git sw','git switch -c t','git commit -m "git st']){
    showPrompt(term,prompt+input);
    assert.equal(pressTab(term),true);
  }
  showPrompt(term,prompt+'git status',prompt.length+6);
  assert.equal(pressTab(term),true);
  showPrompt(term,'git st');
  assert.equal(pressTab(term),true);
  assert.equal(writes().length,4);
});

test('a late branch response cannot overwrite typing, and a visible CMD prompt updates the directory without OSC',async()=>{
  let events,finish;
  const f=fixture(async(name,args)=>{
    if(name==='terminal_open')events=args.onEvent;
    if(name==='terminal_git_branches')return new Promise(resolve=>finish=resolve);
  });
  f.workspace.afterRender();
  await f.workspace.openProject({id:7,name:'项目',target:'D:/work'});
  const term=f.terminals[0];
  showPrompt(term,'CMD D:\\work > git checkout de');
  pressTab(term);
  term.input('v');
  finish([{name:'develop',remote:false}]);
  await tick();
  assert.deepEqual(f.calls.filter(c=>c.name==='terminal_write').map(c=>c.args.data),['v']);
  term.input('\r');
  showPrompt(term,'CMD D:\\other > ');
  events.onmessage({type:'data',data:Buffer.from('output').toString('base64')});
  await new Promise(resolve=>setTimeout(resolve,30));
  assert.equal(f.calls.filter(c=>c.name==='terminal_git_status').at(-1).args.cwd,'D:\\other');
});

test('flat session list filters individual names, preserves live sessions when a profile is deleted',async()=>{
  const f=fixture(undefined,true);await f.workspace.initialize();f.workspace.afterRender();
  const profile={...model.newTerminalProfile('local','powershell'),id:'dev',name:'Dev'};
  f.workspace.profiles=[profile];await f.workspace.createLive(profile);await f.workspace.createLive(profile);
  const rows=()=>[...f.document.querySelectorAll('[data-term-kind=local] > .term-profile-row strong')].map(el=>el.textContent);
  assert.deepEqual(rows(),['Dev','Dev · 2']);
  assert.equal(f.document.querySelector('.term-group-label span').textContent,'2');
  f.document.querySelector('.term-profile-name').click();await tick();
  assert.equal(f.calls.filter(c=>c.name==='terminal_open').length,2);
  const filter=value=>{
    const input=f.document.querySelector('#term-search');
    input.value=value;input.dispatchEvent(new f.window.Event('input',{bubbles:true}));
  };
  filter('· 2');assert.deepEqual(rows(),['Dev · 2']);
  filter('no-match');assert.match(f.document.querySelector('.term-nav-empty').textContent,/没有匹配/);
  filter('');await f.workspace.closeSession(f.workspace.sessions[0]);await f.workspace.createLive(profile);
  assert.deepEqual(rows(),['Dev · 2','Dev']);
  f.document.querySelector('[data-term-action=show-profiles]').click();
  f.document.querySelector('[data-term-action=delete-profile]').click();await tick();
  f.document.querySelector('[data-term-action=show-sessions]').click();
  assert.deepEqual(rows(),['Dev · 2','Dev']);
  assert.equal(f.document.querySelector('.term-profile-menu'),null);
  assert.equal(f.document.querySelectorAll('[data-term-action=close-session]').length,2);
});

test('editing a saved profile does not create an extra session and multiple sessions remain individually selectable',async()=>{
  const f=fixture(async(name,args)=>name==='terminal_save_profile'?args.value:undefined,true);await f.workspace.initialize();f.workspace.afterRender();
  const p={...model.newTerminalProfile('local','cmd'),id:'existing',name:'原连接'};f.workspace.profiles=[p];
  f.workspace.editProfile(p);const input=f.document.querySelector('dialog input[name=name]');input.value='已改名';input.dispatchEvent(new f.window.Event('input',{bubbles:true}));f.document.querySelector('dialog form').dispatchEvent(new f.window.Event('submit',{bubbles:true,cancelable:true}));await tick();
  assert.equal(f.document.querySelector('dialog'),null);assert.equal(f.calls.filter(c=>c.name==='terminal_open').length,0);
  const saved=f.workspace.profiles[0];await f.workspace.createLive(saved);await f.workspace.createLive(saved);
  assert.equal(f.document.querySelectorAll('[data-term-kind=local] > .term-session-row').length,2);const first=f.workspace.sessions[0];f.document.querySelector(`[data-term-action=select][data-id="${first.id}"]`).click();await tick();assert.equal(f.workspace.current,first.id);assert.ok(first.term.focusCalls>1);
  await f.workspace.closeSession(f.workspace.sessions[1]);assert.equal(f.document.querySelectorAll('[data-term-kind=local] > .term-session-row').length,1);assert.equal(f.document.querySelector('.term-session-row.selected button').dataset.id,first.id);
  await f.workspace.closeSession(first);assert.equal(f.document.querySelector('.term-profile-row'),null);
  f.document.querySelector('[data-term-action=show-profiles]').click();
  assert.equal(f.document.querySelector('.term-profile-name').dataset.id,saved.id);
});

test('clicking X removes the session, keeps the saved connection and opens a fresh shell on demand',async()=>{
  const f=fixture(undefined,true);await f.workspace.initialize();f.workspace.afterRender();
  const profile={...model.newTerminalProfile('local'),id:'d',name:'d'};
  f.workspace.profiles=[profile];await f.workspace.createLive(profile);
  const id=f.workspace.current;
  const close=f.document.querySelector('.term-session-row [data-term-action=close-session]');
  close.querySelector('svg').dispatchEvent(new f.window.Event('click',{bubbles:true}));
  close.click();await tick();
  assert.deepEqual(f.calls.filter(c=>c.name==='terminal_close').map(c=>c.args.id),[id]);
  assert.equal(f.calls.some(c=>c.name==='terminal_delete_profile'),false);
  assert.equal(f.document.querySelector('.term-profile-row'),null);
  assert.equal(f.workspace.current,'');
  assert.ok(f.document.querySelector('.term-welcome'));
  f.document.querySelector('[data-term-action=show-profiles]').click();
  assert.equal(f.document.querySelector('.term-profile-name').dataset.id,profile.id);
  f.document.querySelector('.term-profile-name').click();await tick();
  assert.notEqual(f.workspace.current,id);
  assert.equal(f.document.querySelectorAll('.term-session-row').length,1);
});

test('cancelled and failed close keep the session, and the terminal shortcut leaves Ctrl+W to the shell',async()=>{
  for(const accepted of [false,true]){
    let failures=0;
    const f=fixture(async name=>{if(name==='terminal_close'&&!failures++)throw 'close failed';},accepted);
    await f.workspace.initialize();f.workspace.afterRender();
    await f.workspace.createLive({...model.newTerminalProfile('local'),id:'p',name:'dev'});
    const id=f.workspace.current;
    const key={type:'keydown',key:'w',ctrlKey:true,preventDefault(){}};
    assert.equal(f.terminals[0].keyHandler(key),true);
    assert.equal(f.terminals[0].keyHandler({...key,shiftKey:true}),false);await tick();
    assert.equal(f.calls.filter(c=>c.name==='terminal_close').length,Number(accepted));
    assert.equal(f.workspace.current,id);
    assert.equal(f.document.querySelector('.term-session-row [data-term-action=close-session]').disabled,false);
    if(accepted){
      assert.deepEqual(f.messages,['close failed']);
      f.document.querySelector('.term-session-row [data-term-action=close-session]').click();await tick();
      assert.equal(f.document.querySelector('.term-session-row'),null);
    }
  }
});

test('closing the active middle session focuses the next tab; duplicate opens a distinct shell',async()=>{
  const f=fixture(undefined,true);await f.workspace.initialize();f.workspace.afterRender();
  const profile={...model.newTerminalProfile('local'),id:'dev',name:'dev'};
  f.workspace.profiles=[profile];await f.workspace.createLive(profile);
  await f.workspace.duplicateSession(f.workspace.active());
  f.terminals[1].keyHandler({type:'keydown',ctrlKey:true,shiftKey:true,key:'T',preventDefault(){}});await tick();
  const [first,middle,last]=f.workspace.sessions;
  f.document.querySelector(`[data-term-action=select][data-id="${middle.id}"]`).click();
  f.document.querySelector('.selected [data-term-action=close-session]').click();await tick();
  assert.equal(f.workspace.current,last.id);
  assert.equal(f.workspace.sessions[0],first);
  assert.equal(f.workspace.sessions.length,2);
});

test('a failed save preserves the form without starting a terminal',async()=>{
  const f=fixture(async name=>{if(name==='terminal_save_profile')throw 'save failed';});await f.workspace.initialize();f.workspace.afterRender();f.document.querySelector('[data-term-action=new-local]').click();
  const input=f.document.querySelector('dialog input[name=name]');input.value='保留草稿';input.dispatchEvent(new f.window.Event('input',{bubbles:true}));f.document.querySelector('dialog form').dispatchEvent(new f.window.Event('submit',{bubbles:true,cancelable:true}));await tick();
  assert.equal(f.document.querySelector('dialog input[name=name]').value,'保留草稿');assert.match(f.document.querySelector('.term-form-error').textContent,/save failed/);assert.equal(f.calls.filter(c=>c.name==='terminal_open').length,0);
});

test('connection menus float outside the scrolling list, stay in the viewport, and edit the selected connection',async()=>{
  const f=fixture();await f.workspace.initialize();f.workspace.profiles=[{...model.newTerminalProfile('local'),id:'first',name:'第一条连接'},{...model.newTerminalProfile('local'),id:'second',name:'第二条连接'}];f.workspace.render();f.workspace.afterRender();
  f.document.querySelector('[data-term-action=show-profiles]').click();
  const trigger=f.document.querySelectorAll('.term-profile-menu > summary')[1];trigger.getBoundingClientRect=()=>({left:181,right:206,top:540,bottom:567,width:25,height:27});trigger.click();
  const popup=f.document.querySelector('.term-menu-popup');assert.equal(popup.parentElement,f.document.body);assert.equal(f.document.querySelector('.term-profile-list').contains(popup),false);assert.equal(trigger.getAttribute('aria-expanded'),'true');assert.equal(popup.getAttribute('role'),'menu');
  assert.ok(Number.parseFloat(popup.style.left)>=8);assert.ok(Number.parseFloat(popup.style.left)+174<=872);assert.ok(Number.parseFloat(popup.style.top)+144<=612);assert.ok(Number.parseFloat(popup.style.top)<540,'a menu near the bottom opens above its trigger');
  popup.querySelector('[data-term-action=edit-profile]').click();await tick();assert.equal(f.document.querySelector('.term-menu-popup'),null);assert.equal(trigger.getAttribute('aria-expanded'),'false');assert.equal(f.document.querySelector('dialog input[name=name]').value,'第二条连接');
});

test('menus close on outside input, Escape and page changes without leaving a detached popup',async()=>{
  const f=fixture();await f.workspace.initialize();f.workspace.profiles=[{...model.newTerminalProfile('local'),id:'profile',name:'终端'}];f.workspace.render();f.workspace.afterRender();
  f.document.querySelector('[data-term-action=show-profiles]').click();
  const trigger=f.document.querySelector('.term-profile-menu > summary');trigger.getBoundingClientRect=()=>({left:0,right:20,top:40,bottom:67,width:20,height:27});trigger.click();assert.equal(f.document.querySelector('.term-menu-popup').style.left,'8px');
  f.document.body.dispatchEvent(new f.window.Event('pointerdown',{bubbles:true}));assert.equal(f.document.querySelector('.term-menu-popup'),null);
  let restored=false;trigger.focus=()=>{restored=true;};trigger.click();const escape=new f.window.Event('keydown',{bubbles:true,cancelable:true});escape.key='Escape';f.document.dispatchEvent(escape);assert.equal(f.document.querySelector('.term-menu-popup'),null);assert.equal(restored,true);
  trigger.click();assert.ok(f.document.querySelector('.term-menu-popup'));f.workspace.beforeRender();assert.equal(f.document.querySelector('.term-menu-popup'),null);assert.equal(trigger.getAttribute('aria-expanded'),'false');
});

test('an outdated backend shows a restart hint, prevents unavailable actions, and can reload after restart',async()=>{
  let outdated=true;const f=fixture(async name=>{if(name==='terminal_load'&&outdated)throw 'Command terminal_load not found';});
  await f.workspace.initialize();f.workspace.afterRender();
  assert.match(f.document.body.textContent,/应用界面与运行版本不一致/);assert.equal(f.document.body.textContent.includes('Command terminal_load not found'),false);
  assert.equal(f.document.querySelector('[data-term-action=new-local]').disabled,true);assert.equal(f.document.querySelector('.term-new-menu').hasAttribute('inert'),true);
  await f.workspace.action('new-local',f.document.querySelector('[data-term-action=new-local]'));assert.equal(f.document.querySelector('dialog'),null);assert.equal(f.calls.length,1);
  outdated=false;f.document.querySelector('[data-term-action=retry]').click();await tick();
  assert.equal(f.document.querySelector('.term-error'),null);assert.equal(f.document.querySelector('[data-term-action=new-local]').disabled,false);assert.equal(f.calls.filter(call=>call.name==='terminal_load').length,2);
});

test('global app renders preserve the same terminal DOM and unsent AI draft',async()=>{
  const f=fixture();await f.workspace.initialize();const host=f.document.createElement('div');host.textContent='persistent terminal';
  const profile={...model.newTerminalProfile('local'),id:'profile',name:'test'};
  f.workspace.sessions=[{id:'session',name:'test',profile,status:'connected',cwd:'C:/test',host,aiDraft:'还没发送',contactId:'',tasks:[],entries:[]}];f.workspace.current='session';f.workspace.panel='ai';f.workspace.render();f.workspace.afterRender();
  assert.equal(f.document.querySelector('.term-surface-mount').firstChild,host);
  f.workspace.beforeRender();f.document.body.innerHTML='<div>another page</div>';assert.equal(host.isConnected,false);
  f.document.body.innerHTML=f.workspace.view();f.workspace.afterRender();assert.equal(f.document.querySelector('.term-surface-mount').firstChild,host);assert.equal(f.document.querySelector('#term-ai-prompt').value,'还没发送');
  assert.ok(f.document.querySelector('[data-term-action=select][data-id=session]'),'sessions remain selectable after their profile is deleted');
  f.workspace.setAiVisible(false);assert.equal(f.document.querySelector('.term-ai'),null);assert.equal(f.document.querySelector('.terminal-workspace').dataset.aiEnabled,'false');
});

test('unconfirmed server identity cannot reach trust or authentication',async()=>{
  const f=fixture(async name=>name==='terminal_probe_host'?{fingerprint:'SHA256:new',previous:'SHA256:old',trusted:false,changed:true}:undefined);
  await f.workspace.connect({...model.newTerminalProfile('ssh'),id:'remote',name:'remote',host:'localhost',username:'test'});
  assert.deepEqual(f.calls.map(c=>c.name),['terminal_probe_host']);
});

test('AI sends only the explicit task and approvals stay bound to the displayed task',async()=>{
  let finish;const f=fixture(async(name,args)=>{if(name==='terminal_ai_run'){args.onEvent.onmessage({type:'approval',id:'approval-id',title:'执行终端命令',detail:{target:'test',cwd:'/srv',content:'echo test'}});return new Promise(resolve=>{finish=resolve;});}});
  await f.workspace.initialize();const host=f.document.createElement('div');host.textContent='terminal history must stay local';
  const s={id:'session',name:'test',profile:{...model.newTerminalProfile('ssh'),id:'p',name:'test'},status:'connected',cwd:'/srv',host,aiDraft:'检查服务状态',contactId:'',tasks:[],entries:[]};
  f.workspace.sessions=[s];f.workspace.current=s.id;f.workspace.panel='ai';f.workspace.afterRender();const task=f.workspace.ask(s);await tick();f.workspace.render();
  const request=f.calls.find(c=>c.name==='terminal_ai_run');assert.equal(request.args.prompt,'检查服务状态');assert.equal(JSON.stringify(request.args).includes('terminal history must stay local'),false);
  f.document.querySelector('[data-term-action=ai-reject]').click();await tick();const decision=f.calls.find(c=>c.name==='terminal_ai_approve');assert.equal(decision.args.allow,false);assert.equal(decision.args.id,request.args.id);assert.equal(decision.args.approvalId,'approval-id');
  finish('已停止');await task;assert.equal(s.tasks[0].busy,false);assert.equal(s.tasks[0].approvals.length,0);
});

test('local terminal names are optional and preview the next free Shell name',async()=>{
  let count=0;
  const f=fixture(async(name,args)=>name==='terminal_save_profile'?{...args.value,id:'auto-'+(++count)}:undefined);
  await f.workspace.initialize();f.workspace.afterRender();
  const open=()=>{
    f.document.querySelector('[data-term-action=new-local]').click();
    return f.document.querySelector('dialog input[name=name]');
  };
  const save=async()=>{
    f.document.querySelector('dialog form').dispatchEvent(new f.window.Event('submit',{bubbles:true,cancelable:true}));
    await tick();
  };
  const first=open();
  assert.equal(first.hasAttribute('required'),false);
  assert.equal(first.value,'');
  assert.equal(first.placeholder,'留空使用 PowerShell');
  await save();
  assert.equal(f.workspace.sessions[0].name,'PowerShell');
  const second=open();
  assert.equal(second.placeholder,'留空使用 PowerShell (2)');
  second.value='   ';
  await save();
  assert.equal(f.workspace.profiles[1].name,'PowerShell (2)');
  const third=open();
  const shell=f.document.querySelector('dialog [name=shell]');
  shell.querySelector('option[value=cmd]').selected=true;
  shell.dispatchEvent(new f.window.Event('change',{bubbles:true}));
  assert.equal(third.placeholder,'留空使用 CMD');
  await save();
  assert.equal(f.workspace.profiles[2].name,'CMD');
  f.workspace.editProfile(f.workspace.profiles[0]);
  const edited=f.document.querySelector('dialog input[name=name]');
  assert.equal(edited.value,'PowerShell');
  edited.value='';
  await save();
  assert.equal(f.workspace.profiles[0].name,'PowerShell');
  f.workspace.editProfile(model.newTerminalProfile('ssh'));
  assert.ok(f.document.querySelector('dialog input[name=name]').hasAttribute('required'));
});
