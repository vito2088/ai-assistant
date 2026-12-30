# web-bridge

一个目录内维护 Rust crate `assistant-web-bridge` 和 TypeScript 包 `@assistant/web-bridge`。两端共享 [消息样例](tests/messages.json)。Rust 端只依赖 serde 与 serde_json，网页端无运行时依赖。当前包可独立测试，已用于内置编辑器和 Markdown 页面。

## 接入方式

1. 宿主在每次加载受信任的内置文档时创建唯一实例 ID。为该实例创建一个 `Bridge::new(session)`，将同一 ID 传给页面。ID 仅用于关联，不授予权限。
2. [内置页面客户端](../../web/client.ts) 直接导入包的 TypeScript 源码。每个文档只创建一个客户端，向组件注入限定动作的接口。
3. 宿主在 Wry 的 `with_ipc_handler` 回调中核对页面来源和当前实例，按到达顺序调用 `bridge.receive::<PageAction>(request.body())`。每个页面定义独立的 serde 枚举，采用 `#[serde(tag="action", content="payload", deny_unknown_fields)]`。后端另行检查资源授权和用户确认。外部浏览器不注册此回调。
4. 业务完成后调用请求的 `success` 或 `error`，主动推送用 `bridge.event`。宿主再次确认文档仍有效，在 UI 线程将返回的脚本交给对应 WebView 的 `evaluate_script`。禁止将页面提供的字符串直接当作脚本执行。

```ts
import { createBridge } from '@assistant/web-bridge'

type Preview = {
  'preview.ready': { input: Record<string, never>, output: { loaded: boolean } }
}

export function mount(session: string) {
  const bridge = createBridge<Preview>(session)
  const off = bridge.on('preview.changed', (payload, seq) => console.log(seq))
  const ready = bridge.request('preview.ready', {})
  return { ready, unmount() { off(); bridge.dispose() } }
}
```

## 版本 1

每条消息包含 `v` 和 `session`。请求包含递增的 `id`、`action` 和 `payload`。响应按 ID 匹配，允许乱序完成，成功返回 `result`，失败返回公开的 `error.code` 和 `error.message`。事件使用 `event`、`payload` 与整个实例内递增的 `seq`。客户端忽略重复或倒序事件。业务方负责快照恢复和校验事件内容。

请求上限 1 MiB。客户端最多同时等待 64 个请求，默认超时 15 秒。`pagehide` 或 `dispose()` 会拒绝未完成请求并解绑监听。超时和页面退出仅终止客户端等待。后台任务取消与业务幂等由宿主处理。解码拒绝时不执行动作，宿主应记录不含正文的拒绝原因。

## 独立测试

在本目录执行 `cargo test --locked` 和 `node --test tests/client.test.mjs`。后者使用支持直接加载 TypeScript 的 Node 24。测试采用模拟消息通道，不启动 GPUI 或浏览器。
