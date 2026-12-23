// Collect ordinary text and links from the top document only.
(() => {
  const visible = e => e.getClientRects().length && getComputedStyle(e).visibility === 'visible';
  const links = [];
  for (const a of document.links) {
    if (links.length >= 40) break;
    if (!/^https?:$/.test(a.protocol) || !visible(a) || a.href.length > 2048) continue;
    const label = (a.innerText || a.getAttribute('aria-label') || '').trim().slice(0,100);
    if (label) links.push({label,url:a.href});
  }
  if (!document.body) return null;
  const walker = document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT);
  let text = '', n, count = 0;
  while ((n=walker.nextNode()) && text.length<8000 && count++<20000) {
    const p=n.parentElement;
    if (!p || p.isContentEditable || p.closest('script,style,noscript,input,textarea,select,[hidden],[aria-hidden=true]') || !visible(p)) continue;
    const t=n.textContent.trim();
    if (t) text+=t.slice(0,8000)+'\n';
  }
  return {url:location.href,title:document.title.slice(0,160),text:text.slice(0,8000),links};
})()
