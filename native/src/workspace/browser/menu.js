(() => {
  if (window !== window.top) return
  let menu
  const close = () => { menu?.remove(); menu = null }
  addEventListener('pointerdown', e => { if (!e.composedPath().includes(menu)) close() }, true)
  addEventListener('keydown', e => { if (e.key === 'Escape') close() }, true)
  for (const event of ['blur','scroll','resize','pagehide']) addEventListener(event, close, true)
  addEventListener('contextmenu', e => {
    close()
    const target = e.target
    if (!e.isTrusted || e.shiftKey || e.defaultPrevented || !(target instanceof HTMLElement)
        || target.isContentEditable || target.closest('input,textarea,video,audio,img,canvas')) return
    e.preventDefault()
    const lang = navigator.language.toLowerCase().split('-')[0]
    const translations = {
      '复制所选文字':['Copy selection','Copiar selección'],
      '在新标签页打开':['Open in new tab','Abrir en otra pestaña'],
      '复制链接':['Copy link','Copiar enlace'],
      '后退':['Back','Atrás'],'前进':['Forward','Adelante'],
      '刷新':['Reload','Recargar'],'复制网页地址':['Copy page URL','Copiar URL']
    }
    const text = getSelection()?.toString()
    const link = target.closest('a[href]')?.href
    menu = document.createElement('div')
    menu.style.cssText = 'position:fixed;z-index:2147483647;background:white;padding:5px;border-radius:9px;box-shadow:0 4px 24px #0003'
    const root = menu.attachShadow({mode:'closed'})
    const add = (label, run) => {
      const b = document.createElement('button')
      b.textContent = lang === 'zh' ? label : translations[label][lang === 'es' ? 1 : 0]
      b.style.cssText = 'display:block;text-align:left;border:0;background:white;color:#24334c;width:166px;padding:8px;border-radius:5px;cursor:pointer'
      b.onmouseenter = () => b.style.background = '#eef1ff'
      b.onmouseleave = () => b.style.background = 'white'
      b.onclick = ev => { if (ev.isTrusted) { close(); run() } }
      root.append(b)
    }
    const copy = async value => {
      try { await navigator.clipboard.writeText(value) }
      catch { prompt('复制内容',value) }
    }
    if (text) add('复制所选文字', () => copy(text))
    if (/^https?:/i.test(link)) {
      add('在新标签页打开', () => open(link,'_blank','noopener'))
      add('复制链接', () => copy(link))
    }
    add('后退', () => history.back())
    add('前进', () => history.forward())
    add('刷新', () => location.reload())
    add('复制网页地址', () => copy(location.href))
    document.documentElement.append(menu)
    menu.style.left = Math.max(0,Math.min(e.clientX,innerWidth-menu.offsetWidth))+'px'
    menu.style.top = Math.max(0,Math.min(e.clientY,innerHeight-menu.offsetHeight))+'px'
  })
})()
