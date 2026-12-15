// Runs before site scripts in the browser WebView. Keep the menu out of the
// site's styles and don't expose the assistant's IPC or any global functions.
((channel, locale) => {
  const open = window.open.bind(window);
  const labels = {
    en: ['Back', 'Forward', 'Reload', 'Inspect', 'Copy', 'Copy link', 'Open in new tab', 'Copy page address'],
    es: ['Atrás', 'Adelante', 'Actualizar', 'Inspeccionar', 'Copiar', 'Copiar enlace', 'Abrir en otra pestaña', 'Copiar dirección'],
    'zh-CN': ['后退', '前进', '刷新', '检查', '复制', '复制链接', '在新标签页打开', '复制网页地址'],
  }[locale] || [];
  const css = `
    :host{all:initial!important}
    .menu{position:fixed;inset:auto;z-index:2147483647;box-sizing:border-box;margin:0;padding:5px;width:190px;max-width:100vw;max-height:100vh;overflow:auto;border:1px solid #dbe0e8;border-radius:12px;background:#fff;color:#222c39;box-shadow:0 10px 28px #1b2b4129,0 2px 5px #1b2b410d;font:13px/1.4 system-ui,sans-serif;text-align:left;user-select:none;color-scheme:light}
    button{display:flex;align-items:center;gap:10px;width:100%;padding:7px 10px;border:0;border-radius:7px;background:transparent;color:inherit;text-align:left;font:inherit;cursor:pointer}
    button:hover,button:focus-visible{background:#edf3fa;color:#223f63;outline:0}
    svg{width:16px;height:16px;flex:none;stroke:#315882;stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round;fill:none}
    hr{height:1px;margin:4px 6px;border:0;background:#e9edf2}
  `;
  const icons = [
    'M20 12H4m7-7-7 7 7 7', 'M4 12h16m-7-7 7 7-7 7',
    'M20 10a8 8 0 1 0 0 5M20 4v6h-6',
    'M10 20H4V4h16v6M12 12l9 3-4 2-2 4Z',
    'M8 8h12v13H8zM4 16V4h11',
    'M10 13a4 4 0 0 0 6 0l4-4a4 4 0 0 0-6-6l-2 2M14 11a4 4 0 0 0-6 0l-4 4a4 4 0 0 0 6 6l2-2',
    'M14 4h6v6m0-6-9 9m-1-8H4v15h15v-6',
    'M5 3h9l5 5v13H5zM14 3v6h5M9 13h6m-6 4h5',
  ];
  let host;
  function close() {
    host?.remove();
    host = undefined;
  }
  function copy(text) {
    if (navigator.clipboard?.writeText) {
      void navigator.clipboard.writeText(text).catch(() => copyText(text));
    } else copyText(text);
  }
  function copyText(text) {
    const field = document.createElement('textarea');
    field.value = text;
    field.style.cssText = 'position:fixed;opacity:0;left:0;top:0';
    document.documentElement.append(field);
    field.select();
    try { document.execCommand('copy'); } finally { field.remove(); }
  }
  window.addEventListener('contextmenu', event => {
    event.preventDefault();
    event.stopImmediatePropagation();
    if (!event.isTrusted || !document.documentElement) return;
    close();
    const target = event.composedPath()[0];
    const link = target.closest?.('a[href]');
    const href = link && /^https?:$/.test(link.protocol) ? link.href : null;
    const selected = target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement
      ? target.type === 'password' ? '' : target.value.slice(target.selectionStart, target.selectionEnd)
      : window.getSelection()?.toString();
    host = document.createElement('div');
    const shadow = host.attachShadow({ mode: 'closed' });
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(css);
    shadow.adoptedStyleSheets = [sheet];
    const menu = document.createElement('div');
    menu.className = 'menu';
    menu.setAttribute('role', 'menu');
    if (menu.showPopover) menu.popover = 'manual';
    const items = [];
    function add(index, run) {
      const button = document.createElement('button');
      button.type = 'button';
      button.setAttribute('role', 'menuitem');
      const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
      svg.setAttribute('viewBox', '0 0 24 24');
      svg.setAttribute('aria-hidden', 'true');
      const path = document.createElementNS(svg.namespaceURI, 'path');
      path.setAttribute('d', icons[index]);
      svg.append(path);
      button.append(svg, labels[index]);
      button.addEventListener('click', e => {
        if (!e.isTrusted) return;
        close();
        run();
      });
      items.push(button);
      menu.append(button);
    }
    const action = name => () => open(channel + name, '_blank');
    add(0, action('back'));
    add(1, action('forward'));
    add(2, action('reload'));
    menu.append(document.createElement('hr'));
    if (selected) add(4, () => copy(selected));
    if (href) {
      add(6, () => open(href, '_blank', 'noopener'));
      add(5, () => copy(href));
    } else if (!selected) add(7, () => copy(location.href));
    menu.append(document.createElement('hr'));
    add(3, action('inspect'));
    menu.addEventListener('keydown', e => {
      e.stopPropagation();
      const direction = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
      if (e.key === 'Escape' || e.key === 'Tab') close();
      if (!direction) return;
      e.preventDefault();
      const index = items.indexOf(shadow.activeElement);
      items[(index + direction + items.length) % items.length].focus();
    });
    shadow.append(menu);
    document.documentElement.append(host);
    menu.showPopover?.();
    menu.style.left = Math.max(0, Math.min(event.clientX, innerWidth - menu.offsetWidth - 5)) + 'px';
    menu.style.top = Math.max(0, Math.min(event.clientY, innerHeight - menu.offsetHeight - 5)) + 'px';
    items[0].focus({ preventScroll: true });
  }, true);
  window.addEventListener('pointerdown', e => { if (host && e.target !== host) close(); }, true);
  window.addEventListener('scroll', close, true);
  window.addEventListener('resize', close);
  window.addEventListener('blur', close);
  window.addEventListener('pagehide', close);
  document.addEventListener('visibilitychange', close);
})
