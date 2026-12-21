import type {Terminal} from '@xterm/xterm';

type Branch={name:string;remote:boolean};
type Cycle={line:string;prefix:string;matches:string[];index:number};

// Prefer common commands for ambiguous prefixes such as "st", "ch" and "co".
const commands=[
  'status','checkout','commit','switch','add','branch','clone','diff','fetch','init',
  'log','merge','pull','push','rebase','reset','restore','revert','show','stash',
  'tag','cherry-pick','clean','config','remote','rm','mv','blame','bisect','reflog',
  'worktree','submodule','apply','archive','describe','grep','help','ls-files',
  'ls-remote','merge-base','range-diff','rev-parse','shortlog','sparse-checkout',
];

// Read only the displayed prompt. This also handles history recall and edits made by CMD.
export function cmdLine(term:Terminal){
  const buffer=term.buffer?.active;
  if(!buffer||buffer.type!=='normal')return;
  let row=buffer.baseY+buffer.cursorY;
  let line=buffer.getLine(row);
  if(!line||line.translateToString(true,buffer.cursorX))return;
  let text=line.translateToString(false,0,buffer.cursorX);
  while(line.isWrapped&&row>0&&text.length<8192){
    line=buffer.getLine(--row);
    if(!line)return;
    text=line.translateToString(false)+text;
  }
  const match=/^(?:CMD )?([a-z]:\\[^>]*?) *> ?(.*)$/i.exec(text);
  if(match)return {cwd:match[1],input:match[2]};
}

function branchNames(branches:Branch[],command:string,remote?:string){
  const names=new Set<string>();
  for(const branch of branches){
    const short=branch.name.slice(branch.name.indexOf('/')+1);
    if(remote){
      if(command==='push'&&!branch.remote)names.add(branch.name);
      if(command==='pull'&&branch.remote&&branch.name.startsWith(remote+'/'))names.add(short);
    }else if(command==='branch'){
      if(!branch.remote)names.add(branch.name);
    }else if(branch.remote&&['switch','checkout'].includes(command)){
      names.add(short);
      if(command==='checkout')names.add(branch.name);
    }else names.add(branch.name);
  }
  // A ref can legally contain CMD operators and expansion characters.
  return [...names].filter(name=>/^[\p{L}\p{N}_][\p{L}\p{N}_./+-]*$/u.test(name));
}

export class CmdGitCompletion {
  private cycle?:Cycle;
  private revision=0;

  constructor(
    private term:Terminal,
    private branches:(cwd:string)=>Promise<Branch[]>,
    private write:(data:string)=>void,
  ){}

  reset(){
    this.revision++;
    this.cycle=undefined;
  }

  tab(){
    const prompt=cmdLine(this.term);
    if(!prompt)return false;
    const {input,cwd}=prompt;
    const previous=this.cycle;
    this.reset();
    if(previous?.line===input){
      this.insert(input,previous.prefix,previous.matches,(previous.index+1)%previous.matches.length);
      return true;
    }
    const subcommand=/^(\s*git(?:\.exe)? +)([a-z-]*)$/i.exec(input);
    if(subcommand){
      const matches=commands.filter(name=>name.startsWith(subcommand[2].toLowerCase()));
      if(!matches.length)return false;
      this.insert(input,subcommand[1],matches,0);
      return true;
    }
    const branch=/^(\s*git(?:\.exe)? +(?:(switch|checkout|merge|rebase|diff|log|show|branch) +|branch +-d +|(pull|push) +([\w.-]+) +))([\p{L}\p{N}_./+-]*)$/iu.exec(input);
    if(!branch)return false;
    const [,prefix,localCommand,remoteCommand,remote,partial]=branch;
    if(partial.startsWith('-'))return false;
    const revision=this.revision;
    void this.branches(cwd).catch(()=>[]).then(branches=>{
      if(this.revision!==revision)return;
      const current=cmdLine(this.term);
      if(current?.input!==input||current.cwd!==cwd)return;
      const names=branchNames(branches,(localCommand??remoteCommand??'branch').toLowerCase(),remote);
      const matches=names.filter(name=>name.startsWith(partial));
      if(matches.length)this.insert(input,prefix,matches,0);
      else this.write('\t');
    });
    return true;
  }

  private insert(input:string,prefix:string,matches:string[],index:number){
    const line=prefix+matches[index]+(matches.length===1?' ':'');
    let common=prefix.length;
    while(common<input.length&&input[common]===line[common])common++;
    const edit='\x7f'.repeat(input.length-common)+line.slice(common);
    if(edit)this.write(edit);
    if(matches.length>1)this.cycle={line,prefix,matches,index};
  }
}
