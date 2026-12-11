import { Channel, invoke } from '@tauri-apps/api/core';
import { t } from '../../shared/i18n';

export async function requestMainAi(instruction: string, text: string, signal: AbortSignal) {
  const catalog = await invoke<{ activeId: string; profiles: { id: string; model: string }[] }>('ai_settings');
  signal.throwIfAborted();
  const profile = catalog.profiles.find(item => item.id === catalog.activeId);
  if (!profile?.model) throw new Error(t('请先在设置中选择一个 AI 模型'));
  const requestId = crypto.randomUUID();
  const cancel = () => { void invoke('ai_cancel', { requestId }).catch(() => {}); };
  signal.addEventListener('abort', cancel, { once: true });
  const channel = new Channel<string>();
  channel.onmessage = () => {};
  try {
    return await invoke<string>('ai_generate', {
      requestId, profileId: profile.id, onDelta: channel, allowTools: false,
      messages: [{ role: 'system', content: instruction }, { role: 'user', content: text }],
    });
  } finally {
    signal.removeEventListener('abort', cancel);
  }
}
