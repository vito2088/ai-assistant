import {readFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
import {test} from 'node:test';
import vm from 'node:vm';
import ts from 'typescript';

const source=await readFile(new URL('../src/features/tools/color-picker.ts',import.meta.url),'utf8');
const code=ts.transpileModule(source,{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText;
function fixture({native=true,invoke=async()=>null,eyeDropper,clipboard=async()=>{}}={}) {
  const calls=[],notices=[],writes=[],exports={};
  const translate=(key,values=[])=>key.replace(/\{(\d+)\}/g,(_,i)=>String(values[i]));
  const api={t:translate,h:translate,invoke:async(command,args)=>{calls.push({command,args});return invoke(command,args);}};
  vm.runInNewContext(code,{exports,require:()=>api,window:native?{__TAURI_INTERNALS__:{}}:{EyeDropper:eyeDropper},navigator:{clipboard:{writeText:async text=>{writes.push(text);await clipboard(text);}}},DOMException});
  const picker=new exports.ColorPicker(()=>{},text=>notices.push(text));
  return {picker,calls,notices,writes};
}
const color={hex:'#0102FF',r:1,g:2,b:255};

test('one native selection copies in Rust, renders HEX/RGB and prevents duplicate pending sessions',async()=>{
  let complete;
  const f=fixture({invoke:()=>new Promise(resolve=>{complete=resolve;})});
  const pending=f.picker.pick();
  assert.equal(f.picker.picking,true);
  await f.picker.pick();
  assert.equal(f.calls.length,1);
  assert.equal(f.calls[0].command,'screen_pick_color');
  complete(color); await pending;
  assert.equal(f.picker.picking,false);
  assert.match(f.picker.view(),/#0102FF/);
  assert.match(f.picker.view(),/RGB 1, 2, 255/);
  assert.equal(f.notices[0],'已复制 #0102FF');
  assert.equal(f.writes.length,0);
});

test('native cancellation preserves the previous result and does not claim to copy',async()=>{
  let result=color;
  const f=fixture({invoke:async()=>result});
  await f.picker.pick();
  result=null; await f.picker.pick();
  assert.match(f.picker.view(),/#0102FF/);
  assert.equal(f.notices.length,1);
  assert.equal(f.picker.picking,false);
});

test('native failure releases the picker so the next attempt can succeed',async()=>{
  let fail=true;
  const f=fixture({invoke:async()=>{if(fail)throw new Error('clipboard busy');return color;}});
  await f.picker.pick();
  assert.match(f.notices[0],/取色失败/);
  assert.doesNotMatch(f.picker.view(),/color-picker-result/);
  assert.equal(f.picker.picking,false);
  fail=false; await f.picker.pick();
  assert.equal(f.notices[1],'已复制 #0102FF');
});

test('browser selection automatically copies an uppercase HEX value and ignores cancellation',async()=>{
  const f=fixture({native:false,eyeDropper:class {async open(){return {sRGBHex:'#ff0010'};}}});
  await f.picker.pick();
  assert.deepEqual(f.writes,['#FF0010']);
  assert.match(f.picker.view(),/RGB 255, 0, 16/);
  const cancelled=fixture({native:false,eyeDropper:class {async open(){throw new DOMException('cancel','AbortError');}}});
  await cancelled.picker.pick();
  assert.equal(cancelled.notices.length,0); assert.equal(cancelled.writes.length,0);
});

test('copy errors never report success and recent colors stay unique and bounded',async()=>{
  const bad=fixture({native:false,eyeDropper:class {async open(){return {sRGBHex:'#ff0010'};}},clipboard:async()=>{throw new Error('denied');}});
  await bad.picker.pick();
  assert.match(bad.notices[0],/取色失败/);
  assert.doesNotMatch(bad.picker.view(),/color-picker-result/);
  let next=color;
  const f=fixture({invoke:async()=>next});
  for(let i=0;i<10;i++){next={hex:`#00000${i}`,r:0,g:0,b:i};await f.picker.pick();}
  await f.picker.pick();
  assert.equal(f.picker.recent.length,8);
  assert.equal(new Set(f.picker.recent.map(c=>c.hex)).size,8);
  await f.picker.copy('#123456');
  assert.equal(f.calls.at(-1).command,'copy_color');
  assert.equal(f.calls.at(-1).args.hex,'#123456');
  const count=f.calls.length;await f.picker.copy('invalid');assert.equal(f.calls.length,count);
});
