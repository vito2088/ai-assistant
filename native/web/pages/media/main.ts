import { createBridge } from '../../../packages/web-bridge/client/index'

type Status = {ready:boolean, playing:boolean, failed:boolean, duration:number, position:number}
type Events = {
  status: {input:Status, output:null}
  close: {input:Record<string, never>,output:null}
}
const bridge = createBridge<Events>('__ASSISTANT_VIEW_ID__')
const root = document.getElementById('root')!
const video = String('__MEDIA_KIND__') === 'video'
const media = document.createElement(video ? 'video' : 'audio')
const hint = document.createElement('div')
root.style.cssText = 'display:flex;flex-direction:column;align-items:center;justify-content:center;gap:18px;border-radius:12px;overflow:hidden;background:'+(video?'#151b29':'#f3f5fc')
if (!video) {
  const cover = document.createElement('div')
  cover.style.cssText = 'width:94px;height:94px;border-radius:25px;background:linear-gradient(140deg,#8291ff,#4650bc);color:white;text-align:center;font:56px/94px system-ui;box-shadow:0 10px 25px #3344aa25'
  cover.textContent = '♫'
  root.append(cover)
}
hint.style.cssText = 'color:'+(video?'#fff':'#344264')
hint.textContent = '正在加载…'
root.append(hint,media)
media.style.cssText = video?'width:100%;height:100%;min-height:0;object-fit:contain':'width:min(540px,88%)'
media.controls = true
media.setAttribute('controlsList','nodownload noremoteplayback')
media.preload = 'metadata'
media.oncontextmenu = e=>e.preventDefault()
function report() {
  const failed = !!media.error
  const ready = media.readyState >= 1 && !failed
  hint.hidden = ready
  if (failed) hint.textContent='当前系统无法播放此文件，请检查格式或编码'
  void bridge.request('status',{ready,failed,playing:!media.paused&&!media.ended&&!failed,
    position:media.currentTime,duration:Number.isFinite(media.duration)?media.duration:0}).catch(()=>{})
}
for (const event of ['loadedmetadata','play','pause','seeked','ended','error','timeupdate']) media.addEventListener(event,report)
bridge.on('control', data=>{
  const {playing,position}=data as {playing?:boolean,position?:number}
  if(typeof position==='number') media.currentTime=position
  if(playing===false) media.pause()
  if(playing===true) void media.play().catch(()=>{hint.hidden=false;hint.textContent='请点击播放按钮'})
})
document.addEventListener('keydown', e=>{
  if (e.key==='Escape' && !document.fullscreenElement) void bridge.request('close',{}).catch(()=>{})
})
window.addEventListener('pagehide',()=>{media.pause();media.removeAttribute('src');media.load()})
media.src='/stream'
