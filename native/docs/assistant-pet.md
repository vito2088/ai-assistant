# AI 页和桌面宠物的共享会话接口

原生版使用 `assistant` 页。原有 `ai` 页仍是独立的 AI 协作功能。新页面不依赖 Codex CLI。宠物形象、桌面窗口、唤醒与动作由宠物项目实现。

## 模型配置与连接检查

在设置的「AI 模型」里添加或编辑配置。填入基础地址与可选密钥后，点击「获取模型列表」会请求该地址下的 `GET /models`。列表按模型 ID 去重，点击任一项回填草稿，也可手动填写模型 ID。请求超时为 25 秒，列表响应上限 4 MiB。

「测试连接」只向 `POST /chat/completions` 发送一条固定测试消息，不携带会话、附件或历史。服务商可能计费。测试超时为 45 秒，回复上限 256 KiB。两项检查都只由设置界面明确触发，不会保存配置或聊天记录，不跟随重定向。回环地址绕过代理。更换服务地址会清空本次输入的密钥，已保存的密钥也不会迁移到新地址。可点击「取消请求」或关闭编辑器，中断接收并忽略迟到结果。换服务后需重新填写密钥，或明确清除原密钥。

## 宠物入口

宠物菜单的「AI 对话」打开当前共享会话。用户确认带入窗口识别文字时，宠物调用 `assistant_new` 并预填本地草稿，最多取前 12000 个字符，保留原会话的输入。此操作不请求模型。用户可检查、编辑或放弃草稿。AI 页支持搜索会话、插入文本文件和预览回复。

## 接入方式

同一个原生进程内，宠物控制器持有 Workspace 的弱引用，在主窗口上下文中调用 `Workspace::dispatch`。跨进程测试可由可信宿主显式以 `--control-stdio` 启动**同一实例**，按 [JSON Lines 协议](automation.md) 发送下列命令。不要另外启动一个桌面实例去模拟共享，也不要并发直写 SQLite。宿主只向宠物暴露此处列出的命令，不向网页或模型开放完整控制通道。正常桌面启动不会开放网络监听或远程控制。当前尚无独立宠物进程的自动发现服务。

| 命令 | 参数与行为 |
| --- | --- |
| `assistant_state` | 返回接口版本 `version:1`、当前会话 `session`（首次为 0）、当前模型配置 ID `model`、可选配置 `models[{id,label}]`、会话摘要 `sessions[{id,turns}]`、运行中 `running`、请求代数 `generation`、失败或停止状态 `failed`。不返回密钥、服务地址和正文。 |
| `assistant_select_model` | 传 `id`，切换共享模型。密钥和服务地址只能在设置中编辑。切换模型后下一次发送会将近期上下文发送给新服务。 |
| `assistant_new` | 新建并选中本机会话，返回更新后的状态。 |
| `assistant_select` | 传已有 `session` 切换。运行中拒绝切换会话。 |
| `assistant_draft` | 传 `session` 和 `text`，打开 AI 页预填输入框。未发送、未联网。拒绝覆盖当前输入。通过 `assistant_state.has_draft` 查看草稿是否存在。宠物的文字摘录优先用这个入口，等待用户确认后再发送。 |
| `assistant_send` | 传当前 `session`、当前配置 `model` 及用户输入 `text`。过期的选择、空消息、超出 48 KiB 和并发请求均拒绝。首次 session=0 会自动建立会话，请使用返回的 ID。 |
| `assistant_messages` | 指定 `session`，可选 `before` 为排他上界。返回 `turns[{id,user,assistant,model}]`，每页最多 20 轮，旧到新。模型字段为生成时的模型名。当前页 `partial` 为生成中的增量累积全文，完成时为 null。此接口包含私人正文。 |
| `assistant_stop` | 指定当前 `session` 停止接收回复。丢弃迟到的分片，不把半轮对话写入历史。服务端可能仍在计算。 |

## 调用示例

```python
# app 是已经连接到共享实例的可信客户端
import time
state = app.call("assistant_state")
if state["model"] and not state["running"]:
    state = app.call("assistant_send", session=state["session"],
                     model=state["model"], text="请帮我列出今天的优先事项")
    session = state["session"]
    while state["running"]:
        time.sleep(0.2)
        state = app.call("assistant_state")
        if state["session"] != session:
            break
        page = app.call("assistant_messages", session=session)
```

设置中添加兼容 Chat Completions 的服务，填写含版本前缀的基础地址和模型名。支持 HTTPS 和本机回环 HTTP。Windows 密钥用当前用户的 DPAPI 保护，临时实例只在内存中保存密钥。环境变量配置可作为名为 `env` 的候选。请求兼容 SSE 与普通 JSON，最多携带最近 20 轮、合计 96 KiB 文本。只传会话内容，不自动读取文件、事项或屏幕。会话及回复在本机数据库持久保存，切换会话时输入草稿保留在内存中。历史删除需在界面二次确认。
