# 脚本和 AI 工具调用

## 运行示例

在仓库根目录用 PowerShell 执行以下命令。示例客户端会启动自己的临时实例，创建测试事项和笔记，截取事项页和浏览器设置页，输出两张 PNG 的路径后关闭应用。

```powershell
Set-Location native
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\my-assistant-native\target"
cargo build --locked
python scripts/assistant.py
```

在 `native/` 下运行以下 Python 代码可以读取功能清单、操作记录、调整标签栏并截图。使用 [客户端](../scripts/assistant.py) 无需第三方包。

```python
from scripts.assistant import Assistant

with Assistant() as app:
    print(app.call("describe"))
    app.call("save_todo", text="整理项目文档")
    item = app.call("list_todos")[0]
    app.call("set_done", id=item["id"], done=True)
    app.call("navigate", page="done")
    print(app.call("screenshot")["path"])
    app.call("navigate", page="browser")
    app.browser("configure", vertical=True, compact=True, engine=1)
    print(app.browser("preferences"))
```

## 连接和权限

普通启动没有控制通道。可信脚本或 AI 工具宿主可以把编译好的 `assistant-native.exe` 作为子进程启动，传入 `--control-stdio` 并连接标准输入输出。只控制自己启动的实例，不连接已经打开的其他窗口，不监听网络。标准输入关闭会退出该实例。

客户端默认加上 `--temporary`。使用 `Assistant(temporary=False)` 将读写正式原生数据库，能访问真实笔记、网页和应用窗口画面。只给可信调用方此权限。使用前关闭其他普通实例以避免缓存不同步。不要把完整通道直接交给不受信任的模型或网站。模型接入时根据任务挑选动作，向用户显示预期影响并按需确认。内置的页面 AI 只处理当前页，不会自行读取事项、笔记、密钥或截图。

截图通过 Windows Graphics Capture 获取当前 GPUI 主窗口，包含嵌入网页和可见表单。仅接受 `screenshot`，没有其他窗口的句柄、全桌面或输出路径参数。返回 `path`、`width` 和 `height`。文件保存在 `%LOCALAPPDATA%\com.myassistant.native\screenshots`，临时实例退出后图片仍保留。请按需清理，分享前先检查是否有敏感内容。首次截图和浏览器截图会额外等待界面绘制。此等待不保证网页加载完成，操作网页前仍需要检查目标页面。窗口最小化或系统禁止捕获时可能超时。

## 版本 1

每行一条 UTF-8 JSON 请求，包含数字 `id` 和 `command`。单行含换行最多 65536 字节，超限会关闭通道。按顺序一问一答。成功返回 `id`、`ok: true`、`result`，失败包含 `ok: false` 和 `error`。格式错误时 ID 可能为 null。运行时参数以 `describe` 的 JSON Schema 为准。Rust 客户端可以直接依赖 [assistant-protocol](../protocol/src/lib.rs)。

```jsonl
{"id":1,"command":{"op":"describe"}}
{"id":2,"command":{"op":"navigate","page":"browser"}}
{"id":3,"command":{"op":"browser","action":{"op":"tabs"}}}
{"id":4,"command":{"op":"screenshot"}}
```

| 主命令 | 用途 |
| --- | --- |
| `describe` / `state` | 命令定义、当前页、编辑和确认状态、记录数量 |
| `navigation` | 返回当前主栏目 `active`、当前页 `page` 和有序 `groups`。每组的 `pages` 列出可用子页，`legacy` 为真表示该页提供旧版入口 |
| `navigate` | 使用 `navigation` 给出的 `page` 名。事项与笔记支持 `all`、`agenda`、`starred`、`overdue`、`open`、`done`、`notes`。项目管理支持 `workbench` 和 `favorites`。应用首页和计算器分别为 `tools` 和 `calculator`。浏览器用 `browser`，本地数据用 `data`。进入旧版入口不会自动启动其他程序 |
| `list_projects` | 返回原生版保存的本地目录快捷入口，包含 `id`、`path`、`favorite`，收藏优先 |
| `add_project` | `path` 为已存在的本地文件夹绝对路径。添加成功返回 `id`，拒绝重复路径 |
| `favorite_project` / `unlink_project` | 按 `id` 设置 `favorite` 或移出列表。后者只删除快捷入口。打开系统文件夹和启动旧版程序由用户在界面点击 |
| `list_todos` / `list_notes` | 返回全部对应记录。界面搜索不影响此结果 |
| `set_sidebar` | `collapsed` 为布尔值。`state.sidebar_collapsed` 返回当前状态 |
| `select_day` | 传 `date` 进入指定日期的周视图，`state.agenda_date` 返回当前选中日。`navigate` 进入 `agenda` 时默认选今天 |
| `plan_todo` | 传事项 `id`，可单独更新 `due` 和 `starred`，至少提供一个 |
| `list_visible` | 读取当前页面和搜索条件下的全部匹配项，顺序与界面一致，包含卷动区域之外的行 |
| `search` | 用 `text` 过滤事项、笔记、项目或应用列表。应用查询返回名称、旧版标识和可用的原生页面 |
| `save_todo` / `save_note` | 传 `text` 新增，指定记录 `id` 则修改 |
| `set_done` | 传事项 `id` 和布尔值 `done` |
| `request_delete` | 传当前列表的记录 `id`，只展示删除确认，不能用脚本确认 |
| `screenshot` | 保存本实例窗口 PNG |
| `collaboration` | 在 `ai` 协作工作区、`ai_tasks` 任务总览和 `ai_members` 成员页使用下方会话动作 |
| `browser` | 按以下动作操作浏览器，先切换到浏览器页 |

| 浏览器动作 | 用途 |
| --- | --- |
| `tabs` / `new_tab` / `select` / `close` | 标签清单、新建、按标签 ID 选择或关闭 |
| `open` / `back` / `forward` / `reload` / `home` | 使用 `address` 访问网址或搜索关键词，后退、前进、刷新、主页 |
| `bookmarks` / `toggle_bookmark` | 列出书签或切换当前页收藏状态 |
| `settings` / `preferences` / `configure` | 切换设置页、读取配置、更新指定字段。可改 `vertical`、`compact`、`hide_bookmarks`、`home`、`engine`。引擎编号 0、1、2 分别对应必应、Google、DuckDuckGo |
| `read` / `snapshot` | 异步读取页面。使用读取时返回的 `revision` 轮询快照，直到 `ready` 为真。设置超时，页面变化后重新读取 |
| `clip_note` | 传 `revision`，把当前网页快照保存到本地笔记，返回 `saved` 和 `truncated`。快照过期时拒绝 |
| `propose_link` / `propose_scroll` | 附上快照 `revision`，使用从 1 开始的链接 `index` 或布尔值 `down`。操作显示在侧栏等用户确认 |

浏览器导航命令返回表示已发起导航。实际抓取前应查询 `tabs`，确认目标标签 URL、标题符合预期，并等待 `loading` 变为 false。动态内容可能继续更新。完整示例见 [本地集成测试](../tests/webview.py)，其中还检查了过期快照、表单字段过滤和确认前不跳转。

## 日程举例

`save_todo` 返回事项 `id`，可直接交给 `plan_todo`。两个命令都支持 `due` 和 `starred`。日期使用本地日历 `YYYY-MM-DD`，支持 1900 至 9999 年。省略或传 null 表示保留已有值，传空字符串清除日期。直接调用 `save_todo` 创建时需要显式传入日期和星标，避免依赖当前界面。未排期的事项在列表中返回 `due: null`。

```python
from datetime import date
from scripts.assistant import Assistant

with Assistant() as app:
    day = date.today().isoformat()
    task = app.call("save_todo", text="确认排期", due=day)
    app.call("plan_todo", id=task["id"], starred=True)
    app.call("select_day", date=day)
    print(app.call("list_visible"))
    app.call("set_sidebar", collapsed=True)
    print(app.call("screenshot"))
```

[日程脚本测试](../tests/planner.py) 包含无效日期、清空日期、星标筛选以及折叠侧栏的例子。

## 本机项目示例

以下代码只在临时实例中创建目录快捷入口。返回的项目列表可能含有个人路径。

```python
from pathlib import Path
from scripts.assistant import Assistant

with Assistant() as app:
    print(app.call("navigation"))
    app.call("navigate", page="workbench")
    project = app.call("add_project", path=str(Path.cwd()))
    app.call("favorite_project", id=project["id"], favorite=True)
    app.call("navigate", page="favorites")
    print(app.call("list_projects"))
    app.call("unlink_project", id=project["id"])
```

## 应用与计算器

`calculate` 接收 `expression` 并返回字符串 `result`。使用 12 位有效数字，百分号表示前一项除以 100。输入上限为去除空白后 256 个算式字符。无效算式不会写入历史。`calculator_history` 以倒序返回当前进程最近 8 次成功计算，退出后清空。应用列表中的旧版入口仅供用户点击，脚本不能通过导航启动外部程序。

```python
with Assistant() as app:
    app.call("navigate", page="tools")
    app.call("search", text="计算")
    print(app.call("list_visible"))
    app.call("navigate", page="calculator")
    print(app.call("calculate", expression="(125+75)×15%"))
    print(app.call("calculator_history"))
```

命令行查询示例和拒绝路径见 [应用测试](../tests/tools.py)。

## AI 协作

以下示例只在临时实例中新建会话、填写草稿并查看进度。脚本控制默认关闭。

```python
from scripts.assistant import Assistant

with Assistant() as app:
    app.call("navigate", page="ai")
    def team(op, **fields):
        return app.call("collaboration", action=dict(op=op, **fields))

    thread = team("create", title="验收方案")["id"]
    reviewer = team("save_member", name="测试工程师", model="", instructions="按风险给出验收条件")
    team("assign", id=thread, writer=None, reviewer=reviewer["id"], review=True)
    team("draft", id=thread, text="列出三个验收场景", review=True)
    print(team("threads"))
    app.call("navigate", page="ai_tasks")
    print(team("tasks"))
```

| 动作 | 字段和结果 |
| --- | --- |
| `threads` | 返回当前、上一会话、聚焦轮次和会话摘要。自动标题可能包含任务开头，列表不返回完整历史或草稿 |
| `create` / `select` / `previous` | 新建时可传项目快捷入口 `project` 和最多 80 字的 `title`。按会话 `id` 选择或切回上一会话 |
| `filter` | 传 `text` 和布尔值 `active_only`，同步左侧筛选并返回匹配会话的 `ids` |
| `members` / `member` | 前者列出名称、成员 ID 和模型 ID，后者按 `id` 读取指定成员的角色说明 |
| `save_member` | 传 `name`、`model`、`instructions`，指定已有 `id` 时更新。名称最多 32 字，模型最多 160 字，角色说明最多 4000 字。模型和角色说明允许空字符串 |
| `assign` | 传会话 `id`、成员 ID `writer` 和 `reviewer` 以及布尔值 `review`。一次替换两项分工，省略或传 null 恢复该步骤默认模型。草稿内容不变 |
| `tasks` / `focus` | 前者列出各轮 `id`、所属 `thread`、模型、进度、两步成员名称、重试来源 `retry_of` 和更新时间 `changed`（Unix 毫秒）。后者传 `turn` 打开具体轮次 |
| `filter_tasks` | 传 `text` 和 `status`（`all`、`active`、`failed`、`stopped`、`done`）同步总览筛选并返回匹配的任务 `ids`。不改变 `tasks` 的全量结果 |
| `retry` | 传已选会话 `id` 和已失败或停止的 `turn`，仅回环服务可脚本重试。已有起草结果时只发复核，保留待发草稿。返回新 `turn` 和原 `retry_of` |
| `read` | 明确请求指定会话 `id` 的草稿和完整轮次，最新在前。只给可信客户端开放 |
| `draft` | 使用 `id`、`text`、`review` 覆盖该会话的草稿与复核选择，不发送 |
| `start` | 传已选中会话的 `id`，仅回环模型可由脚本发起，返回 `turn`。远程服务需在界面点击发送 |
| `stop` | 同时传会话 `id` 与 `turn` 停止接收该轮结果，不能撤回服务端已收到的请求 |

轮询 `tasks` 中的 `phase`，执行阶段为 `writing`、`reviewing`，结束为 `done`、`failed`、`stopped`。进度取 `completed` 和 `steps`。详见[协作说明](collaboration.md)和[本地模拟模型测试](../tests/collaboration.py)。
