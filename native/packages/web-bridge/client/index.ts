type Transport = EventTarget & { ipc?: { postMessage(body: string): void } };
type Pending = {
  resolve: (value: unknown) => void;
  reject: (error: Error) => void;
  timer: ReturnType<typeof setTimeout>;
};
type Listener = (payload: unknown, sequence: number) => void;

export function createBridge<Actions extends Record<string, { input: unknown; output: unknown }>>(
  session: string,
  host: Transport = window,
) {
  const ipc = host.ipc;
  if (!session || typeof ipc?.postMessage !== 'function') throw new Error('Bridge unavailable');
  const pending = new Map<number, Pending>();
  const listeners = new Map<string, Set<Listener>>();
  let nextId = 0;
  let lastSeq = 0;
  let closed = false;

  function take(id: number) {
    const entry = pending.get(id);
    if (entry) {
      pending.delete(id);
      clearTimeout(entry.timer);
    }
    return entry;
  }

  function receive(event: Event) {
    const body: unknown = (event as CustomEvent).detail;
    if (typeof body !== 'string') return;
    let msg;
    try { msg = JSON.parse(body); } catch { return; }
    if (msg?.v !== 1 || msg.session !== session) return;
    if (typeof msg.event === 'string') {
      if (!Number.isSafeInteger(msg.seq) || msg.seq <= lastSeq) return;
      lastSeq = msg.seq;
      listeners.get(msg.event)?.forEach(fn => fn(msg.payload, msg.seq));
    } else if (msg.ok === true && 'result' in msg) {
      take(msg.id)?.resolve(msg.result);
    } else if (msg.ok === false && typeof msg.error?.message === 'string') {
      take(msg.id)?.reject(Object.assign(new Error(msg.error.message), { code: msg.error.code }));
    }
  }

  function dispose() {
    closed = true;
    host.removeEventListener('assistant:message', receive);
    host.removeEventListener('pagehide', dispose);
    listeners.clear();
    for (const id of pending.keys()) take(id)?.reject(new Error('Bridge closed'));
  }
  host.addEventListener('assistant:message', receive);
  host.addEventListener('pagehide', dispose);

  return {
    dispose,
    on(event: string, listener: Listener) {
      if (closed) throw new Error('Bridge closed');
      const group = listeners.get(event) ?? new Set<Listener>();
      listeners.set(event, group);
      group.add(listener);
      return () => {
        group.delete(listener);
        if (!group.size && listeners.get(event) === group) listeners.delete(event);
      };
    },
    async request<K extends keyof Actions & string>(
      action: K, payload: Actions[K]['input'], timeoutMs = 15000,
    ): Promise<Actions[K]['output']> {
      if (closed) throw new Error('Bridge closed');
      if (pending.size >= 64) throw new Error('Bridge busy');
      const id = ++nextId;
      const body = JSON.stringify({ v: 1, session, id, action, payload });
      if (new TextEncoder().encode(body).length > 1024 * 1024) throw new Error('Message too large');
      return new Promise<unknown>((resolve, reject) => {
        const timer = setTimeout(() => take(id)?.reject(new Error('Bridge timeout')), timeoutMs);
        pending.set(id, { resolve, reject, timer });
        try { ipc.postMessage(body); }
        catch (error) { take(id); reject(error); }
      }) as Promise<Actions[K]['output']>;
    },
  };
}
