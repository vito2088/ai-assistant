import { createBridge } from '../packages/web-bridge/client/index'

type Part = {name:string,text:string,next?:number|null,grid?:string|null}
type Actions = {
  reload_part: {input:{ticket:number,offset:number},output:Part}
  reload_done: {input:{ticket:number,applied:boolean},output:null}
  read_part: {input:{offset:number},output:Part}
  ready: { input: Record<string, never>, output: Part }
  changed: { input: { dirty:boolean }, output: null }
  shortcut: { input: {key:'save'|'new_sheet'|'save_as'|'reload'|'close'|'next'|'previous'}, output:null }
  save_ack: { input: {ticket:number,dirty:boolean}, output:null }
  editor_tools: {input:{wrap:boolean,search:boolean},output:null}
  cursor: { input: {line:number,column:number,lines:number}, output:null }
  oversized: { input: {ticket:number}, output:null }
  snapshot: { input: { text:string, ticket:number, offset:number,last:boolean }, output:null }
  png: { input: {rev:number,first:boolean,last:boolean,data:string},output:null }
  notice: { input: {message:string},output:null }
  mounted: { input: Record<string, never>, output:null }
}

export const root = document.getElementById('root')!
export const bridge = createBridge<Actions>('__ASSISTANT_VIEW_ID__')
document.addEventListener('click', e => {
  if (e.target instanceof Element && e.target.closest('a')) e.preventDefault()
})
export function failed(e: unknown) {
  root.textContent = '页面加载失败，请关闭后重新打开'
  console.warn(e)
}

bridge.on('appearance', data => {
  const prefs = data as {dark:boolean,language:string}
  document.documentElement.classList.toggle('dark',prefs.dark)
  document.documentElement.lang=prefs.language
})
