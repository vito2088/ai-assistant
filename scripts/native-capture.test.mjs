import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import vm from 'node:vm';
import assert from 'node:assert/strict';
import { test } from 'node:test';
import ts from 'typescript';
import { parseHTML } from 'linkedom';

const compile = async file => ts.transpileModule(await readFile(new URL(file, import.meta.url), 'utf8'), {
  compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
}).outputText;
const code = await compile('../src/features/tools/tools.ts');
const preferenceExports = {};
vm.runInNewContext(await compile('../src/features/capture/capture-preferences.ts'), {exports:preferenceExports});
const {captureTextPreferences} = preferenceExports;
const tick = () => new Promise(resolve => setImmediate(resolve));
function fixture(handler, confirm) {
  const calls = [], notices = [];
  const api = {
    t: (key, args) => key.replace(/\{(\d+)\}/g, (_, index) => args?.[Number(index)] ?? `{${index}}`), h: key => key, getLocale: () => 'zh-CN',
    confirm,
    invoke: async (command, args) => { calls.push({command,args}); return handler?.(command,args) ?? (command === 'list_capture_drafts' ? [] : undefined); },
    captureKinds: ['screenshot', 'recording'], captureIcon: () => '', captureTextPreferences,
    NativeCaptureBridge: class { constructor(hooks) { this.hooks = hooks; } },
    TimeTools: class { input() {} async action() { return false; } }, ColorPicker: class {}, CaptureShortcuts: class { values = {}; errors = {}; busy = false; async initialize() {} },
    DrawingTool: class {}, DiskCleanup: class { mount() {} },
  };
  const exports = {};
  vm.runInNewContext(code, {exports, require: () => api, window: {setTimeout}, document: {}, DOMException, URL, clearInterval});
  const tools = new exports.Tools(() => {}, text => notices.push(text));
  tools.native = true; tools.shortcutsReady = true; tools.displayId = 1;
  return {tools,calls,notices};
}

test('the screen-off launcher waits for confirmation and only invokes Windows once', async () => {
  let decide;
  const confirmations = [];
  const f = fixture(undefined, (message, options) => {
    confirmations.push({ message, options });
    return new Promise(resolve => { decide = resolve; });
  });
  f.tools.setVisibleSections(['screenOff']);
  const { document } = parseHTML(f.tools.view());
  const button = document.querySelector('button[data-action="tool-screen-off"]');
  assert.ok(button);
  const action = () => f.tools.action(button.dataset.action, button);
  let pending = action();
  await tick();
  await action();
  assert.equal(confirmations.length, 1);
  assert.equal(confirmations[0].options.focusCancel, true);
  assert.equal(f.calls.length, 0);
  decide(false);
  assert.equal(await pending, true);
  assert.equal(f.calls.length, 0);

  pending = action();
  await tick();
  decide(true);
  assert.equal(await pending, true);
  assert.deepEqual(f.calls.map(call => call.command), ['turn_off_display']);
  assert.equal(f.tools.section, null);

  f.tools.setVisibleSections([]);
  await f.tools.action(button.dataset.action, button);
  assert.equal(f.calls.length, 1);
});

test('a stale desktop backend asks the user to restart instead of exposing an unknown command', async () => {
  const f = fixture(command => { throw `Command ${command} not found`; }, async () => true);
  f.tools.setVisibleSections(['screenOff']);
  await f.tools.action('tool-screen-off', { dataset: {} });
  assert.match(f.notices[0], /完全退出并重新启动小助手/);
  await f.tools.startNative('screenshot');
  assert.match(f.tools.error, /完全退出并重新启动小助手/);
});

test('screenshot and recording keep independent window visibility options', () => {
  const f = fixture();
  f.tools.section = 'recording';
  f.tools.input({ id: 'tool-hide-helper', checked: false });
  f.tools.section = 'screenshot';
  f.tools.input({ id: 'tool-hide-helper', checked: true });
  assert.deepEqual(f.calls.map(({ args }) => [args.hideScreenshot, args.hideHelper]), [
    [false, false], [true, false],
  ]);
});

test('starting a screenshot leaves the main view unchanged until the snapshot is taken', async () => {
  const { tools } = fixture();
  let renders = 0;
  tools.changed = () => renders++;
  await tools.runShortcut('screenshot');
  tools.nativeBridge.hooks.started({ id: 'test', kind: 'screenshot' });
  assert.equal(renders, 0);
  assert.equal(tools.busy, true);
});

test('Windows UI starts Rust capture with no PNG source, WebView editor or JS window hiding', async () => {
  const f = fixture(); await f.tools.runShortcut('screenshot');
  assert.deepEqual(f.calls.map(c => c.command), ['configure_native_capture','start_native_capture']);
  assert.equal(f.calls[0].args.hideScreenshot, false);
  assert.equal(f.calls[0].args.hideHelper, true);
  assert.equal(f.calls[1].args.kind,'screenshot');
  assert.equal(f.tools.busy,true);
  await f.tools.runShortcut('screenshot');
  assert.equal(f.calls.length,2);
  await f.tools.nativeFinished({id:'a',kind:'screenshot',result:{action:'copied'}});
  assert.equal(f.tools.busy,false);
  assert.deepEqual(f.notices,['图片已复制']);
});
test('failed native launch releases UI and reports failure', async () => {
  const f=fixture(command=>{if(command==='start_native_capture')throw new Error('GPU unavailable');});
  await f.tools.runShortcut('screenshot');
  assert.equal(f.tools.busy,false); assert.match(f.tools.error,/GPU unavailable/);
});
test('late completion cannot clear a newer capture and recording stop waits for encoder flush', async () => {
  const f=fixture(command=>command==='screen_recording_status'?{active:false,path:'test.mp4',error:null}:undefined);
  f.tools.nativeSessionId='new'; f.tools.busy=true;
  await f.tools.nativeFinished({id:'old',kind:'screenshot',result:{action:'cancelled'}});
  assert.equal(f.tools.busy,true);
  f.tools.busy=false; f.tools.status.active=true;
  let stopped=false;
  const task=f.tools.stopRecording().then(()=>{stopped=true;});
  await new Promise(resolve=>setImmediate(resolve)); assert.equal(stopped,false);
  await f.tools.nativeFinished({id:'new',kind:'recording',result:{action:'recorded',path:'test.mp4'}});
  await task; assert.equal(stopped,true); assert.equal(f.tools.recording,false);
});
test('Windows shortcut registrations are delegated directly to Rust', async () => {
  const f=fixture();
  await f.tools.shortcuts; // Backend is separately verified by capture-shortcuts tests.
  const source=await readFile(new URL('../src/features/tools/tools.ts',import.meta.url),'utf8');
  assert.match(source,/this.native \? invoke\('register_native_capture_shortcut'/);
  assert.doesNotMatch(source,/native_screenshot_prototype|tool-capture-engine|warm_capture_overlay/);
});

const bridgeCode=await compile('../src/features/capture/native-capture-bridge.ts');
test('OCR bridge rehydrates pending requests and discards stale translations after a new request', async()=>{
  const listeners=new Map(), replies=[]; let resolveTranslation;
  const api={
    listen:async(name,callback)=>listeners.set(name,callback),
    invoke:async(command,args)=>{
      if(command==='native_capture_pending_ocr')return {id:'a',revision:1,text:'first',path:'',translate:true};
      if(command==='native_capture_ocr_result')replies.push(args.result);
    },
    translateCaptureText:async text=>text==='first'?new Promise(resolve=>{resolveTranslation=resolve;}):'translated',
  };
  const exports={};vm.runInNewContext(bridgeCode,{exports,require:()=>api,AbortController,Blob});
  const b=new exports.NativeCaptureBridge({started(){},finished(){},error(){},shortcut(){}});
  await b.initialize();await b.adopt('a');
  listeners.get('native-capture-ocr')({payload:{id:'a',revision:2,text:'second',path:'',translate:true}});
  resolveTranslation('stale'); await new Promise(resolve=>setImmediate(resolve));
  assert.equal(replies.length,1);assert.equal(replies[0].revision,2);assert.equal(replies[0].translated,'translated');
  listeners.get('native-capture-finished')({payload:{id:'a',kind:'screenshot'}});
  listeners.get('native-capture-ocr')({payload:{id:'a',revision:3,text:'closed',path:'',translate:true}});
  await new Promise(resolve=>setImmediate(resolve));assert.equal(replies.length,1);
});


test('native icons are generated from the current Web UI SVG source',async()=>{
  const source=await readFile(new URL('../src/features/capture/capture-icons.ts',import.meta.url),'utf8');
  const native=await readFile(new URL('../src-tauri/src/capture/native_icon_data.rs',import.meta.url),'utf8');
  assert.ok(native.includes(createHash('sha256').update(source.replace(/\r\n/g,'\n')).digest('hex')),'Regenerate native icons with python scripts/generate-native-icons.py');
});

test('translation is nested below OCR and legacy translation-only preferences are off after reload',async()=>{
  const f=fixture((command,args)=>command==='get_setting' && args.key==='capture_preferences'
    ? JSON.stringify({autoOcr:false,autoTranslate:true,fps:15}) : undefined);
  await f.tools.reloadSettings();
  assert.equal(f.tools.preferences.autoOcr,false);
  assert.equal(f.tools.preferences.autoTranslate,false);
  assert.equal(f.tools.preferences.fps,15);
  const {document}=parseHTML(f.tools.settingsView('screenshot'));
  const child=document.querySelector('.capture-ocr-settings #capture-auto-translate-setting');
  assert.ok(child);
  assert.ok(child.querySelector('input').hasAttribute('disabled'));
  assert.ok(!child.querySelector('input').hasAttribute('checked'));
  f.tools.input({id:'capture-auto-translate',checked:true,disabled:false});
  assert.equal(f.calls.filter(c=>c.command==='set_setting').length,0);
});

test('turning OCR off saves both switches together and re-enabling it never restores translation',async()=>{
  const f=fixture();
  Object.assign(f.tools.preferences,{autoOcr:true,autoTranslate:true});
  f.tools.input({id:'capture-auto-ocr',checked:false,disabled:false});
  await tick();
  const saves=()=>f.calls.filter(c=>c.command==='set_setting').map(c=>JSON.parse(c.args.value));
  assert.equal(saves().length,1);
  assert.equal(saves()[0].autoOcr,false);
  assert.equal(saves()[0].autoTranslate,false);
  f.tools.input({id:'capture-auto-ocr',checked:false,disabled:false});await tick();
  assert.equal(saves().length,1); // input/change events must not save the same transition twice.
  f.tools.input({id:'capture-auto-ocr',checked:true,disabled:false});await tick();
  assert.equal(saves()[1].autoOcr,true);
  assert.equal(saves()[1].autoTranslate,false);
  const {document}=parseHTML(f.tools.settingsView('screenshot'));
  assert.ok(!document.querySelector('#capture-auto-translate').hasAttribute('disabled'));
  f.tools.input({id:'capture-auto-translate',checked:true,disabled:false});await tick();
  assert.equal(saves()[2].autoTranslate,true);
});

test('pending saves block conflicting switch updates and failures restore both switches',async()=>{
  let fail;
  const f=fixture(command=>command==='set_setting'?new Promise((_,reject)=>{fail=reject;}):undefined);
  Object.assign(f.tools.preferences,{autoOcr:true,autoTranslate:true});
  f.tools.input({id:'capture-auto-ocr',checked:false,disabled:false});
  const {document}=parseHTML(f.tools.settingsView('screenshot'));
  assert.ok(document.querySelector('#capture-auto-ocr').hasAttribute('disabled'));
  assert.ok(document.querySelector('#capture-auto-translate').hasAttribute('disabled'));
  f.tools.input({id:'capture-auto-ocr',checked:true,disabled:false});
  assert.equal(f.calls.filter(c=>c.command==='set_setting').length,1);
  fail(new Error('write failed')); await tick();
  assert.equal(f.tools.preferences.autoOcr,true);
  assert.equal(f.tools.preferences.autoTranslate,true);
  assert.equal(f.tools.savingTextPreferences,false);
  assert.match(f.notices[0],/write failed/);
});

const editorSource=ts.createSourceFile('editor',await readFile(new URL('../src/features/capture/system-capture-editor.ts',import.meta.url),'utf8'),ts.ScriptTarget.Latest,true);
const editorFunctions=['startSession','scheduleOcr','invalidateOcr'].map(name=>editorSource.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text===name).getText(editorSource)).join('\n');
const editorCode=ts.transpileModule(editorFunctions,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText;
function editorFixture(preferences,aiEnabled=true) {
  const timers=[],errors=[],replaceChildren=()=>{};
  const scope=vm.createContext({
    captureTextPreferences, Blob, createImageBitmap:async()=>({width:80,height:60}),
    recording:false,sessionId:null,dock:{replaceChildren},root:{replaceChildren},canvas:{},border:{},bar:{},hint:{},textInput:{},ocrPanel:{hidden:true},
    document:{body:{setAttribute(){}}},setLocale(){},t:key=>key,renderBar(){},paint(){},renderOcr(){},image:undefined,
    console:{error: (...args)=>errors.push(args.map(String).join(' '))},emit:async name=>errors.push(name),region:{width:20,height:20},sourceVisible:false,translateRequested:false,
    autoOcr:false,autoTranslate:false,aiEnabled:true,ocrOpen:false,ocrDismissed:false,ocrRevision:0,ocrLoading:false,
    translationController:undefined,translatedText:'',translationError:'',translating:false,ocrTimer:undefined,ocrQueued:false,ocrText:'',ocrError:'',
    clearTimeout(){},window:{setTimeout(fn,delay){timers.push({fn,delay});return 1;}},
    invoke:async(command,args)=>{
      if(command==='get_setting') {
        if(args.key==='capture_preferences')return JSON.stringify(preferences);
        if(args.key==='feature_visibility')return JSON.stringify({aiChat:aiEnabled});
      }
      return new ArrayBuffer(0);
    },
  });
  vm.runInContext(editorCode,scope);
  return {scope,timers,errors};
}
test('system capture never schedules OCR or translation when OCR is off, including old saved combinations',async()=>{
  for(const autoTranslate of [false,true]) {
    const f=editorFixture({autoOcr:false,autoTranslate});
    await f.scope.startSession({id:'one',path:'one.png'});
    assert.deepEqual(f.errors,[]);
    assert.equal(f.scope.canvas.width,80);
    f.scope.scheduleOcr();
    assert.equal(f.timers.length,0);
    assert.equal(f.scope.ocrOpen,false);
    assert.equal(f.scope.translateRequested,false);
    // Explicit toolbar recognition remains available independently of automatic display.
    f.scope.sourceVisible=true;f.scope.scheduleOcr(true);
    assert.equal(f.timers.length,1);assert.equal(f.timers[0].delay,0);
  }
});
test('system capture schedules original text with optional translation and respects hidden AI',async()=>{
  for(const autoTranslate of [false,true]) for(const aiEnabled of [false,true]) {
    const f=editorFixture({autoOcr:true,autoTranslate},aiEnabled);
    await f.scope.startSession({id:'one',path:'one.png'});f.scope.scheduleOcr();
    assert.deepEqual(f.errors,[]);
    assert.equal(f.scope.canvas.width,80);
    assert.equal(f.timers.length,1);
    assert.equal(f.scope.sourceVisible,true);
    assert.equal(f.scope.translateRequested,autoTranslate && aiEnabled);
  }
});

const geometryCode = ts.transpileModule(['endpoint','rect','drawMark'].map(name =>
  editorSource.statements.find(n => ts.isFunctionDeclaration(n) && n.name?.text === name).getText(editorSource)
).join('\n'), {compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText;

test('system editor constrains shapes and clips strokes within the selected image',()=>{
  const scope=vm.createContext({}); vm.runInContext(geometryCode,scope);
  const bounds={x:10,y:20,width:100,height:80};
  const square=scope.endpoint('rectangle',{x:60,y:60},{x:200,y:90},bounds,true);
  assert.equal(square.x,100); assert.equal(square.y,100);
  const arrow=scope.endpoint('arrow',{x:60,y:60},{x:200,y:180},bounds,true);
  assert.ok(Math.abs(arrow.x-100)<.001 && Math.abs(arrow.y-100)<.001);
  const pen=scope.endpoint('pen',{x:60,y:60},{x:200,y:70},bounds,false);
  assert.equal(pen.x,110); assert.equal(pen.y,70);
});

test('system editor draws a filled proportional arrow and ignores a zero-length arrow',()=>{
  const scope=vm.createContext({}); vm.runInContext(geometryCode,scope);
  for(const length of [0,4,100]) {
    const points=[],calls=[];
    const context={save(){},restore(){},beginPath(){},moveTo(x,y){points.push([x,y]);},lineTo(x,y){points.push([x,y]);},stroke(){calls.push('stroke');},closePath(){calls.push('closed');},fill(){calls.push('fill');}};
    scope.drawMark(context,{kind:'arrow',points:[{x:50,y:50},{x:50+length,y:50}],color:'#f00',width:12});
    assert.deepEqual(calls,length===0?[]:['stroke','closed','fill']);
    assert.ok(points.every(([x,y])=>x>=50 && x<=50+length && Math.abs(y-50)<=length*.26));
  }
});
