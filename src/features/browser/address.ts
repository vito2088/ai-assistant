export function addressTarget(input: string) {
  const address = input.trim();
  if (!address) return null;
  const explicitHttp = /^https?:\/\//i.test(address);
  const host = address.split(/[/?#]/, 1)[0];
  const bareHost = !/\s/.test(address) && /^(?:localhost|\[[\da-f:]+\]|[^:.]+(?:\.[^:.]+)+):?\d*$/i.test(host);
  if (explicitHttp || bareHost) {
    const loopback = /^(?:localhost|127(?:\.\d{1,3}){3}|\[::1\])(?::\d+)?$/i.test(host);
    const url = new URL(explicitHttp ? address : `${loopback ? 'http' : 'https'}://${address}`);
    if (url.username || url.password) throw new Error('无法在应用内打开此地址');
    return url.href;
  }
  if (/^[a-z][\w+.-]*:/i.test(address)) throw new Error('无法在应用内打开此地址');
  const search = new URL('https://www.bing.com/search');
  search.searchParams.set('q', address);
  return search.href;
}
