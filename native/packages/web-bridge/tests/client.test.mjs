import test from 'node:test';
import assert from 'node:assert/strict';
import { createBridge } from '../client/index.ts';
import fixtures from './messages.json' with { type: 'json' };

function setup() {
  const host = new EventTarget();
  const sent = [];
  host.ipc = { postMessage: text => sent.push(JSON.parse(text)) };
  const send = msg => host.dispatchEvent(new CustomEvent('assistant:message', { detail: JSON.stringify(msg) }));
  return { bridge: createBridge('view-1', host), sent, send, host };
}

test('rejects a host without Wry IPC', () => {
  assert.throws(() => createBridge('view-1', new EventTarget()), /unavailable/);
});

test('matches the Rust envelopes even when replies arrive out of order', async () => {
  const { bridge, sent, send } = setup();
  const first = bridge.request('preview.ready', {});
  assert.deepEqual(sent[0], fixtures.request);
  const second = bridge.request('preview.ready', {});
  send({ ...fixtures.reply, session: 'old', result: null });
  send(fixtures.error);
  send(fixtures.reply);
  await assert.rejects(second, { code: 'denied' });
  assert.deepEqual(await first, fixtures.reply.result);
  bridge.dispose();
});

test('events are ordered, deduplicated and unsubscribed', () => {
  const { bridge, send } = setup();
  const received = [];
  const off = bridge.on('preview.changed', p => received.push(p));
  send(fixtures.event);
  send(fixtures.event);
  off();
  send({ ...fixtures.event, seq: 2 });
  assert.deepEqual(received, [fixtures.event.payload]);
  bridge.dispose();
});

test('timeout, transport errors, limits and teardown', async () => {
  const { bridge, host, send } = setup();
  await assert.rejects(bridge.request('wait', {}, 1), /timeout/);
  send(fixtures.reply);
  await assert.rejects(bridge.request('large', 'a'.repeat(1024 * 1024)), /too large/);
  const pending = bridge.request('wait', {});
  host.ipc.postMessage = () => { throw new Error('offline'); };
  await assert.rejects(bridge.request('wait', {}), /offline/);
  host.dispatchEvent(new Event('pagehide'));
  await assert.rejects(pending, /closed/);
  await assert.rejects(bridge.request('wait', {}), /closed/);
});
