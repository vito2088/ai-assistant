# 脚本和 AI 工具调用

### [桌宠模式](pet.md)

`app.call("set_pet_mode", enabled=True)` 进入桌宠，传 False 恢复主窗口。重复调用不会重复创建窗口。`app.call("pet_state")` 返回 enabled、character、size、ai 和 observing。脚本不能启动观察或读取识别结果。

## 新版 AI 与设置

[AI 对话和桌面宠物共享接口](assistant-pet.md)列出了模型选择、会话、分页消息、发送和停止请求的参数。该页 ID 为 `assistant`，与原有 `ai` 协作页分开。

- `navigation` 返回每组可见页面和子功能 `features`。用 `configure_feature(feature, visible?, position?)` 修改子项，位置从 0 开始。隐藏最后一项会隐藏栏目，设置始终保留。通过 `configure_group` 重新显示父级时恢复全部子项。
- `backup_state` 返回 available、busy、failed、queued 和导入预览统计。`backup_now` 异步备份到本机目录。临时实例禁用。导出、选择导入文件、确认及取消只能通过设置界面操作。仅支持与当前原生数据库结构一致的可信副本，包含会话与本机加密配置；密钥不能跨 Windows 用户解密。每天首次启动创建一次快照，自动快照保留最近七份。
- 旧版文档导入与仅导入文字只在正式实例的设置页确认执行。协议不接受旧库或图片路径。导入测试使用 [legacy/tests.rs](../core/src/legacy/tests.rs) 中的临时库及合成 PNG。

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

### 关于与更新

`native_update_state` 返回当前原生版的 `version`、`license`、`product`、`latest`、`status` 与 `can_install`。设置页可用 `preview_native_update` 请求显示检查提示，`cancel_native_update_preview` 取消提示。两个命令都不会访问网络。确认查询、打开项目仓库及打开发布页只在用户点击时执行。可在临时实例运行 `python tests/native_updates.py`。

状态包括 idle、preview、checking、no_package、current、available、downloading 和 failed。检查最近 30 条发布记录。仅正式实例可在界面发起下载，校验成功后启动安装向导。脚本不能直接执行安装。

### 基本命令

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
| `set_topmost` | 传入布尔值 `enabled`，仅影响本次运行的主窗口。`state` 返回 `topmost` 和是否配置项目编辑器 `external_editor_configured`。启动外部编辑器和文件移动仅允许在界面发起 |
| `configure_group` | 指定 `group` 栏目 ID，可设 `visible` 和从 0 开始的 `position`。设置固定在底部 |
| `set_compact` | 传入布尔值 `compact`，可通过 `state` 查询 |
| `add_subtask` | 传入 `parent` 和 `text`，可附带 `due` 与 `starred`。列表返回 `depth`、`parent` 及 `tags`。拒绝第四级 |
| `list_terminals` | 查询会话状态。`completing` 表示当前本地 Shell 正在查询 Git 补全候选。脚本不能输入终端命令 |
| `open_disk_cleanup` | Windows 应用页打开「磁盘管理」，仅读取固定磁盘容量，不启动文件扫描。 |
| `disk_cleanup_state` | 查询是否打开、磁盘数、读取或扫描状态、候选数量、勾选数量和字节数、确认状态及完成统计。不会返回路径和文件名。 |
| `preview_disk_cleanup` | 仅在用户扫描并勾选文件后显示确认页。空选择或重复请求会拒绝。不能通过脚本启动回收、打开系统设置、传入删除路径或代替用户确认。 |
| `editor_state` / `select_editor_tab` | 前者返回当前标签状态和 `tabs` 数组。后者按已打开的 `id` 切换，关闭后旧 ID 失效。状态包含 `ready`、`dirty`、`saving`、`readonly`、`confirming`。文本标签还提供从 1 开始的行号 line、UTF-16 列号 column 和总行数 lines，未就绪时为 0。不返回文件名、路径、正文，不允许脚本保存或丢弃草稿 |
| `prepare_todo_reminder` | 事项列表传 `id` 打开指定时间草稿。默认取事项正文。未来日期默认 09:00，未排期、今天或逾期默认从现在起 10 分钟（按分钟显示，可跨午夜）。已有提醒草稿、未保存的分类、批量整理、编辑中或正文超过 200 字时拒绝。返回值和提醒页 `state.reminder_draft` 仅含 `kind/date/time/has_text`。在界面确认添加后才创建独立提醒，修改事项日期不会联动已创建的提醒。 |
| `add_reminder_at` | 传 `text`、本地日期 `date`（YYYY-MM-DD）和 `time`（HH:MM 或 HH:MM:SS）直接创建一次性提醒并返回 `id`。拒绝过去、超过 3650 天、无效或有歧义的本地时间。`list_reminders` 区分 `scheduled` 和 `countdown`，仅倒计时支持暂停。 |
| `save_reminder` | 新增使用 `app.call("save_reminder", text="交接", screen=False, schedule={"kind":"countdown","seconds":90})`。指定时间传 `{"kind":"scheduled","date":"2028-01-01","time":"09:00"}`。正文 1 到 200 字，倒计时 1 秒到 365 天。传已有 `id` 原地修改，省略 `schedule` 保留截止时间和状态。传新时间则重新排期，暂停的倒计时修改时长后仍暂停。返回 `id`。 |
| `filter_reminders` / `reminder_view` | 在提醒页调用 `app.call("filter_reminders", filter="running", query="专注", kind="countdown")`。状态 filter 支持 all、running、paused、due、acknowledged。类型 kind 支持 countdown（倒计时）、scheduled（指定时间）、all（默认）。搜索忽略大小写，传空字符串清除搜索。counts 按类型和搜索词统计各状态数量，ids、pausable 和 resumable 还受状态筛选限制。筛选不影响后台弹窗及完整列表。 |
| `set_countdowns_paused` | 例如 `app.call("set_countdowns_paused", ids=view["pausable"], paused=True)`。按明确传入的 1 至 500 个不同编号操作，传 false 继续。存在无效编号、指定时间、状态不符或重复编号时整批回滚。成功返回完整列表。 |
| `snooze_reminders` | 在提醒列表调用 `view = app.call("reminder_view")`。若 `due_ids` 非空，可用 `app.call("snooze_reminders", ids=view["due_ids"], minutes=15)`。分钟数仅支持 5、15、30。同批使用同一新到期时间。 |
| `acknowledge_reminders` | `app.call("acknowledge_reminders", ids=view["due_ids"])` 将到期提醒标为已处理，保留历史。两种批量命令都要求当前筛选内 1 至 500 个不同的到期编号，支持指定子集。离开列表、打开编辑框、筛选不符或状态变化时拒绝。失败整批回滚，成功返回完整列表。 |
| `set_reminder_screen` | 传 id 和布尔值 screen，切换单条提醒的弹窗并返回完整列表。已处理或正在编辑的记录不可切换。 |
| `copy_reminder_draft` | 在提醒页传 id 打开新草稿，保留正文和弹窗偏好。未来时间照抄，倒计时取剩余时长，到期或已处理记录默认 5 分钟。手动保存后新增，原记录不变。 |
| `set_reminder_preset` | 倒计时草稿中传 minutes 为 5、10、15、30 或 60，返回 seconds。只修改草稿，保存后生效。 |
| `open_reminder_draft` / `cancel_reminder_draft` | 在提醒页面打开新增表单或传 `id` 编辑已有任务。取消或按 Esc 放弃修改。草稿已打开时拒绝覆盖。 |
| `acknowledge_reminder` / `delete_reminder` | 传 `id` 确认到期提醒或删除任务，返回列表。确认后保留已处理记录，直到手动删除。列表的 `screen` 表示是否显示独立屏幕横条，`acknowledged` 表示已处理。 |
| `snooze_reminder` | 传已到期的提醒 `id`，可选参数 `minutes` 支持 5、15、30，省略时从当前时间起延后 5 分钟。例如 `{"op":"snooze_reminder","id":1,"minutes":15}`，返回完整列表。暂停中或未到期的提醒不可延后。 |
| `set_reminder_paused` | 传 `id` 和布尔值 `paused` 暂停或继续，返回提醒列表。列表提供 `paused` 和 `remaining_seconds`，暂停时 `at` 为 null。拒绝已到期和重复操作。 |
| `add_reminder` / `list_reminders` | 传入 `text` 和 `minutes` 添加提醒，查询时无需参数 |
| `navigation` | 返回当前主栏目 `active`、当前页 `page` 和有序 `groups`。每组的 `pages` 列出可用子页，`visible` 表示是否在侧栏展示。隐藏只影响显示。opened 数组提供 group、count 和 expanded。折叠时 expanded 表示右侧菜单可见，调用 set_open_group 指定 group 可显示菜单，传 null 关闭，未知分组会被拒绝。 |
| `set_open_group` | 传入 `navigation.opened` 中的 `group` 展开该组，传入 null 收起。查询只返回分组、数量和展开状态 |
| `set_file_places` | 在文件页传入布尔值 `visible` 切换快速访问，结果见 `navigation.file_places` |
| `pin_application` | 传入 `group` 和布尔值 `pinned` 修改快捷应用，结果见 `navigation.groups` 的 `pinned` 字段 |
| `open_project_tab` | 用已有项目的 `id` 打开或切换项目文件夹，返回文件标签状态。多项目示例见 [侧栏集成测试](../tests/workspace_rail.py) |
| `navigate` | 使用 `navigation` 给出的 `page` 名。工作台用 `home`。事项与笔记支持 `all`、`agenda`、`starred`、`overdue`、`open`、`done`、`notes`。项目管理支持 `workbench` 和 `favorites`。应用首页和计算器分别为 `tools` 和 `calculator`。浏览器用 `browser`，本地数据用 `data`。终端、文件、编辑器、AI 和提醒分别用 `terminal`、`files`、`editor`、`assistant`、`reminders` |
| `system_apps_list` / `system_apps_state` | 在 tools 页打开系统应用，传 `refresh:true` 重新读取。轮询 state 至 `loading` 为 false，检查 `failed`。名称、发布者、版本和图标只在本机界面显示。返回临时编号 `id`、`icon`、`can_open` 和 `uninstall`（registered、settings、protected）。 |
| `system_apps_page` | 传从 1 开始的 `page`，每页 10 项。用 `search` 按名称、发布者和版本过滤，搜索或翻页取消待确认操作，刷新后旧编号失效。 |
| `system_apps_action` | `action` 为 open、uninstall 时传当前页编号 `id`。settings、cancel、back 不带编号。仅打开确认、取消或返回内置应用。查询 state 的 `pending`、`selected`、`acting` 判断进度。最终启动须在界面点击。只有 registered 可请求启动已登记的卸载程序，启动成功不代表已卸载。 |
| `list_projects` | 返回本地目录快捷入口，包含 `id`、`path`、`favorite`、`git`、`display_name`、`launcher`（default、folder 或 editor）、`last_opened`（毫秒或 null）。收藏优先，同组最近启动的项目在前。程序路径不回传 |
| `open_project_branches` | 在全部项目或收藏项目页，传已登记项目 `id` 打开分支弹窗。异步查询当前分支、本地分支和本机已缓存的远程跟踪分支，不联网。 |
| `project_branches` | 无参数。轮询至 `loading` 为 false，检查 `open`、`failed`、`head`、`total`、`pages`、`offset`、`rows`、`selected` 和 `switching`。关闭后只返回 `open: false`。 |
| `filter_project_changes` | 明细页传 `text` 和 `kind`（all、staged、modified、untracked 或 conflicts），忽略大小写匹配相对路径和原名。空串与 all 取消筛选。回到第一页，`project_branches.status` 提供 `change_matches`、`change_kind`、`change_searching`，不回传查询词。差异序号以筛选后的当前页为准。 |
| `review_project_changes` | 在明细页传 `action` 打开确认。单项 `stage`、`unstage` 必须带当前页行号 `index`（1 至 6），`stage_all`、`commit`、`cancel` 不带行号。脚本不能填写提交说明或确认执行。仅界面按键可最终写入。 |
| `project_change_diff` | 明细页内传 `index`（1 至 6）预览已跟踪文件，0 返回明细。通过 `project_branches.status` 查询 `diff_index`、`diff_loading`、`diff_failed` 和 `diff_truncated`。仅界面显示正文，暂存和未暂存差异各限 32 KiB、160 行。不预览未跟踪、冲突或无法无损解码路径的文件。 |
| `project_change_page` | 在分支弹窗中传 `page`，从 1 开始，每页 6 条，0 返回分支列表。`project_branches.status` 提供 `change_count`、`change_pages`、`change_page`，文件名与路径仅在界面显示。未跟踪目录展开到文件。 |
| `filter_project_branches` / `project_branch_page` | 用 `text` 按名称忽略大小写搜索，传空串恢复。用 `page` 跳转至从 1 开始的页码，每页 6 行。筛选和翻页会清除选择。 |
| `select_project_branch` / `close_project_branches` | 按结果中的完整 `reference` 预选分支，拒绝 `disabled` 或不在当前筛选中的分支。关闭弹窗无需参数。最终切换或创建跟踪分支需用户在界面确认。 |
| `refresh_project_branch` | 对应项目行的「刷新分支」，按项目 `id` 异步读取当前 Git 分支，使用 `list_projects` 查看结果 |
| `refresh_project_status` | 对应项目页工具栏的「刷新状态」。仅刷新当前列表中符合筛选条件的项目，跳过正在读取的项目，返回排队数量 `queued`。两种刷新均只读取本机 Git 状态，不拉取远端 |
| `add_project` | `path` 为已存在的本地文件夹绝对路径。添加成功返回 `id`，拒绝重复路径 |
| `favorite_project` / `unlink_project` | 按 `id` 设置 `favorite` 或移出列表。后者只删除快捷入口。打开系统文件夹由用户在界面点击 |
| `list_todos` / `list_notes` | 返回全部对应记录。界面搜索不影响此结果 |
| `set_sidebar` | `collapsed` 为布尔值。`state.sidebar_collapsed` 返回当前状态 |
| `agenda_week` | 进入日程后调用，返回选中周从周一至周日的日期 `date`、待办数 `pending` 和完成数 `done`，不受列表搜索影响。将事项正文拖到同周的另一天相当于仅用 `plan_todo` 修改日期，选中日保持不变。 |
| `select_day` | 传 `date` 进入指定日期的周视图，`state.agenda_date` 返回当前选中日。`navigate` 进入 `agenda` 时默认选今天 |
| `plan_todos` | 在事项列表传 1 至 500 个不同的 `ids` 和必填的 `due`，统一设置日期，空字符串清除排期。保留星标、正文和层级。任一记录不存在则全部回滚。可用 `list_todos` 核对。 |
| `suggest_todo_date` | 传入 `text`，按本地日历识别开头的今天、明天、后天、下周一至下周日及 YYYY-MM-DD，返回 `due` 或 null。只解析日期，脚本保存时仍需显式传入 `due`。 |
| `undo_todo_toggle` | 传入 `state.undo_toggle_id` 对应的事项 `id`，撤销本次运行最近一次有效的完成状态切换。已撤销、记录不存在或 ID 不匹配时拒绝。 |
| `plan_todo` | 传事项 `id`，可单独更新 `due` 和 `starred`，至少提供一个 |
| `list_visible` | 读取当前页面和搜索条件下的全部匹配项，顺序与界面一致，包含卷动区域之外的行 |
| `search` | 用 `text` 过滤事项、笔记、项目、文件或应用列表。应用查询返回名称和可用页面 |
| `save_todo` / `save_note` | 传 `text` 新增，指定记录 `id` 则修改 |
| `prepare_todo_from_note` | 在笔记列表传入可见的笔记 `id`，将 Markdown 正文复制到空白事项草稿，返回 `page` 与 `has_draft`。不复制图片或标签，不自动保存。已有事项草稿、正在编辑或事项被隐藏时拒绝。可查 `state.has_todo_draft`。 |
| `preview_entry` | 在事项或笔记页传入 `list_visible` 返回的 `id`，在当前页面预览该记录的 Markdown 快照。记录不可见或正在编辑时拒绝。 |
| `entry_preview_state` / `close_entry_preview` | 查询或关闭预览，返回 `open` 和记录 `id`。草稿预览仅由界面打开，`id` 为空，查询不返回正文。没有预览时关闭会报错。切换页面自动关闭。 |
| `set_done` | 传事项 `id` 和布尔值 `done` |
| `request_delete` | 传当前列表的记录 `id`，只展示删除确认，不能用脚本确认 |
| `screenshot` | 保存本实例窗口 PNG |
| `collaboration` | 在 `ai` 协作工作区、`ai_tasks` 任务总览和 `ai_members` 成员页使用下方会话动作 |
| `browser` | 按以下动作操作浏览器，先切换到浏览器页 |

| 浏览器动作 | 用途 |
| --- | --- |
| `tabs` / `new_tab` / `select` / `close` | 标签清单、新建、按标签 ID 选择或关闭 |
| `address_suggestions` | `app.browser("address_suggestions", open=True)` 清空并聚焦地址栏，有历史时显示建议。传 False 收起并恢复当前网址。仅限普通网页或起始页。查询 `tabs.suggesting` 可知是否处于建议模式，结果不含建议内容。 |
| `open` / `back` / `forward` / `reload` / `home` | 使用 `address` 访问网址或搜索关键词，后退、前进、刷新、主页 |
| `history` / `history_state` | 切换历史页，查询 `open`、`total`、`confirming`、`save_failed`，不回传历史内容。 |
| `filter_history` | 在历史页调用 `app.browser("filter_history", range="last_7_days")`，支持 all、today、last_7_days、last_30_days，按本地自然日计算，含今天。`history_state` 还返回 range 和叠加本地搜索后的匹配数 matched。脚本不能指定或读取搜索词。确认清空期间拒绝切换范围，重新进入历史页恢复 all。 |
| `prompt_clear_history` | 在非空历史页打开清空确认，只有本机界面可以执行，再次调用 `history` 关闭历史页可取消。 |
| `create_bookmark_folder` / `rename_bookmark` / `bookmark_position` | 创建空文件夹传 `name`（1 至 32 字），给已有书签改名传 `url` 和 `title`（1 至 500 字）。传 `sidebar` 布尔值切换左侧与顶部书签栏。 |
| `bookmarks` / `toggle_bookmark` | 列出书签或切换当前页收藏状态 |
| `settings` / `preferences` / `configure` | 切换设置页、读取配置、更新指定字段。可改 `vertical`、`compact`、`hide_bookmarks`、`home`、`engine`。引擎编号 0、1、2 分别对应必应、Google、DuckDuckGo |
| `read` / `snapshot` | 异步读取页面。使用读取时返回的 `revision` 轮询快照，直到 `ready` 为真。设置超时，页面变化后重新读取 |
| `clip_note` | 传 `revision`，把当前网页快照保存到本地笔记，返回 `saved` 和 `truncated`。快照过期时拒绝 |
| `propose_link` / `propose_scroll` | 附上快照 `revision`，使用从 1 开始的链接 `index` 或布尔值 `down`。操作显示在侧栏等用户确认 |

浏览器导航命令返回表示已发起导航。实际抓取前应查询 `tabs`，确认目标标签 URL、标题符合预期，并等待 `loading` 变为 false。动态内容可能继续更新。完整示例见 [本地集成测试](../tests/webview.py)，其中还检查了过期快照、表单字段过滤和确认前不跳转。

## 磁盘管理

磁盘管理的界面测试脚本为 `python tests/disk_cleanup.py`。用户在磁盘管理中选择固定盘，分别扫描缓存与临时文件或至少 100 MiB 的大文件。切换磁盘、取消扫描或离开工具页会丢弃未提交的选择。每类最多列出 5000 项，支持分类、逐项和按页勾选。确认后再次核对目录、文件身份和时间，使用 Windows 回收站。系统回收站中的文件仍可能占用空间。后台回收开始后不能通过取消扫描撤销。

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

### 查询当前 Git 分支

项目页的 `search` 同时匹配路径与已读取的分支名，忽略大小写。搜索本身不启动 Git。刷新完成后，`list_visible` 按新结果重新筛选。

系统应用示例可依次调用 `app.call("navigate", page="tools")`、`app.call("system_apps_list")` 和 `app.call("system_apps_state")`。读取完成后，`app.call("system_apps_action", action="settings")` 显示系统设置确认，`app.call("system_apps_action", action="cancel")` 取消。脚本不接受注册表项、路径或任意命令。截图可能包含软件名称和版本。

在项目页执行 `app.call("open_project_launcher", id=project_id)` 可查看启动设置。`app.call("close_project_dialog")` 取消。显示名称限 100 字，留空使用目录名。启动方式可选全局默认、系统文件夹或由系统选择器选定的本机 .exe。启动编辑器时只传入项目目录，不经过命令行解释器。更换目录时，原始路径模式修改项目入口，已选电脑档案模式只更新该档案的映射。不会移动文件。

用已添加的项目 ID 调用 `refresh_project_branch`，返回 `{"id":1,"status":"loading"}`。同一项目正在查询时复用该请求。未登记或已移出的 ID 会被拒绝。只查询该目录自身的 Git 仓库，不切换分支。移出项目会丢弃尚未返回的结果。

```python
import time
from pathlib import Path
from scripts.assistant import Assistant

with Assistant() as app:
    project = app.call("add_project", path=str(Path.cwd().parent))
    app.call("refresh_project_branch", id=project["id"])
    for _ in range(100):
        git = app.call("list_projects")[0]["git"]
        if git["status"] != "loading":
            print(git)
            break
        time.sleep(0.05)
    else:
        raise TimeoutError("等待分支结果超时")
```

`list_projects` 和项目页的 `list_visible` 都返回最近一次查询的 `git` 对象。状态为 `branch` 时，`branch` 字段为完整分支名，例如 `feature/demo`。其余状态下该字段为 null。状态包括未查询 `unknown`、读取中 `loading`、分离头指针 `detached`、没有 .git 入口 `no_repository`、缺少 Git `missing_git` 和读取失败 `unavailable`。

## 应用与计算器

`calculate` 接收 `expression` 并返回字符串 `result`。使用 12 位有效数字，百分号表示前一项除以 100。输入上限为去除空白后 256 个算式字符。无效算式不会写入历史。`calculator_history` 以倒序返回当前进程最近 8 次成功计算，退出后清空。脚本不能通过导航启动外部程序。

支持 `sq(x)`、`sqrt(x)`、`inv(x)`、`abs(x)`，可组合输入，例如 `sqrt(sq(3)+sq(4))` 得到 5。界面上的函数键对整个输入框求值。负数开方、零的倒数或溢出会拒绝计算。

乘方可按「xʸ」或输入 `^`。例如 `app.call("calculate", expression="2^3^2")` 返回 `{"result":"512"}`，连幂从右往左算。`-2^2` 得到 −4，`(-2)^2` 得到 4。已提交的负数结果按「xʸ」会自动加括号。指数可用 Ans、负数或百分数，例如 `2^-3` 得到 0.125，`9^50%` 得到 3。底数为零时指数须为正，底数为负时指数须为整数。

在计算器页可使用以下命令，均不新增历史记录。

- `app.call("calculator_state")` 查询当前计算预览 preview、上次成功结果 last 和是否正在显示已提交结果 showing_result。空白、不完整、无效或超过 4096 字节的输入不显示预览。预览不写历史。界面上的「复制结果」只在用户点击时写入剪贴板。
- `app.call("insert_last_result")` 等同屏幕键盘 Ans，返回 calculator_state。空输入或刚计算完时填入上次结果，在运算符或左括号后以括号包裹插入。无历史或缺少运算符时拒绝。刚计算完时点数字、小数点或左括号开始新算式，点运算符继续计算。
- `app.call("calculator_memory", action="store")` 计算当前输入并存入本次运行的记忆。另有 read 查询、recall 回填、add 累加、subtract 累减、clear 清空。返回 memory 字符串，空值为 null。空记忆按零开始累加和累减，不能直接回填。计算失败时保留原值。
- `app.call("recall_calculation", index=0, expression=True)` 回填最近的原算式，传 False 回填结果。index 从 0 开始按新到旧，返回 value。界面可分别点击算式或结果。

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

## 新版扩展命令

示例中的 ID 取自当前实例的列表。状态查询不会返回终端输出、图片、审批内容或密钥。

| 命令 | 行为 |
| --- | --- |
| `organize_entry` | 在事项或笔记页传 `id`、`category`、字符串数组 `labels`。图片由用户选择 |
| `list_tags` / `save_tag` / `delete_tag` | 按当前事项或笔记独立管理。用 `app.call("save_tag", name="早班", color="#4075D1")` 创建标签。传 `previous` 指定原名可改名或改色。删除传 `name`，正文中的 #词 保留。改名和删除同步更新分类标签。标签限 1 至 24 字，不能含空白。 |
| `filter_tag` | 传 `name` 仅看已分配该标签的记录，空串筛选未分配标签的记录，省略取消筛选。与搜索条件同时生效。切页清除。 |
| `reparent_todo` | 传 `id`，可选目标上级 `parent`（省略置顶层）和新同级目标 `before`（省略放末尾）。移动整个子树，拒绝循环和超过三级。拖至子项按钮可成为下级，拖至行前可换上级并排序。 |
| `set_todo_timeline` / `todo_timeline` | 设置 `period` 为 `day`、`week`、`month` 或 `none` 并保存在本机。按最上层可见事项的计划日期分组，未排期时用本地创建日期。周一为每周起点，组按日期降序。查询返回 `period` 和含 `label`、`ids` 的 `groups`，与 `list_visible` 同序。 |
| `move_entry` | 传 `id` 和同级目标 `before`。传 null 移至末尾 |
| `group_project` | 传 `id`、`machine`、`workspace`，每个名称最多 40 字，空串清除。列表和搜索同步更新 |
| `reload_editor` | 无参数，仅适用于编辑器当前已就绪的文本标签。返回 `editor_state`。有草稿时 `confirm_reload` 为真，等待用户确认。脚本不能代替确认。正在保存、读取、确认或处于预览时拒绝。 |
| `add_folder_to_editor` | 文件管理列表中传 `child` 指定本页可见文件夹的精确名称。省略时使用当前目录。返回编辑器状态。 |
| `add_selected_folders_to_editor` | 通过 `select_files` 选取当前页 1 至 64 个文件夹后调用。包含文件、隐藏项或无效目录时拒绝整批操作。现有根目录去重，返回 `editor_state`。 |
| `set_editor_wrap` | 布尔值 `enabled` 切换当前文本标签的自动换行，轮询 `editor_state.wrap`。只影响显示。 |
| `set_editor_search` | 布尔值 `open` 打开或关闭查找替换面板，轮询 `editor_state.search_open`。搜索文本和替换操作由用户在界面完成。 |
| `prompt_editor_line` | 显示行号输入框，用户输入并确认。脚本直接定位请用 `go_to_editor_line`。 |
| `go_to_editor_line` | 传正整数 line，移动到当前文本标签的指定行首。等待 editor_state.lines 大于零后调用，跳转完成后轮询 line 和 column。弹窗打开、只读预览或越界时拒绝。 |
| `add_editor_project` | 传已登记项目的 `id`，在当前工作区追加目录，恢复该项目上一次访问的已打开文本标签。相同路径只展开一次，最多 64 个根目录。 |
| `prompt_close_editor_project` | 传 `editor_state.tree.items` 的临时根目录 `id`，要求编辑器可见且项目有就绪的文本标签。状态 `closing_project` 返回待确认根 ID。仅用户可在界面取消、仅移出目录或关闭项目并放弃其草稿。项目归属按最长匹配根目录判定。保存或重载中、没有关联标签、重复确认和无效 ID 会拒绝。 |
| `refresh_editor_tree` | 异步刷新所有已展开的层级，保留各根目录的展开状态。空工作区会拒绝。 |
| `remove_editor_root` | 传 `editor_state.tree.items` 中的 `id`，仅移出侧栏，保留标签、草稿和磁盘文件。最后一个根目录移出后隐藏侧栏。根目录 ID 仅在本次工作区有效，与项目 ID 分开。 |
| `open_project_tree` | 传已登记项目的 `id`。替换当前目录树并异步读取目录，轮询 `editor_state.tree` 的 `loading` 和 `rows`。文件打开仍需点击 |
| `editor_state` | `tabs` 含标签 ID、就绪、修改、保存、只读和画板标志。文本标签附带 `encoding`、`line_ending`（LF、CRLF、CR）及 `root_id`（未关联项目时为 null）。使用 `select_editor_tab` 切换。 |
| `file_selection`、`disk_state` | 查询选中数、批处理和确认状态，或查看扫描状态和统计。扫描、移动和回收均由用户发起 |
| `list_terminals`、`remote_state` | 会话返回鼠标模式、选区和 AI 建议状态。远程文件页只返回状态信息，脚本不能执行上传下载。传输期间 `transfer` 包含 `done`、`total` 字节数与 `cancelling`，其余时间为 null。总量为 0 表示空文件或尚无大小信息 |
| `capture_panel` | 在 Windows 内置应用列表调用 `app.call("capture_panel", panel="recording")` 或选择 `screenshot`。使用 `home` 返回，停用的工具不能打开。切页只展示设置，不能启动捕获。 |
| `capture_state` | 查看 `panel`、`active`、`recording`、`progress`（可用时含 `active/paused/elapsed/failed`，秒数扣除暂停）、`drafts_open`、`drafts_count`、`drafts_busy`、`deleting` 和 `options`。目录仅返回是否自定义，不含路径或图像。 |
| `configure_capture` | Windows 应用页空闲时调节 `display`（有效显示器编号）或录屏的 `delay`（0、3、5、10 秒）、`fps`（15、30、60）、`cursor`（布尔）。例如 `app.call("configure_capture", delay=5, fps=30, cursor=False)`。打开截图或录屏页后可单独设置 `hide_helper`，例如 `app.call("configure_capture", hide_helper=True)`。返回的 options 用 `hide_screenshot` 和 `hide_recording` 分别记录两项偏好。目录、自动 OCR、草稿、开始及控制捕获只在本机操作。 |
| `app_shortcuts_state` | 只读。关闭时只返回 `open:false`，打开时另有 `count` 和 `mode`（`list/edit/remove/launch`），不返回名称或路径。应用页「自定义启动」使用系统选择器按电脑档案登记最多 128 项，打开和移除需在本机确认。脚本不能指定目标或执行程序。 |
| `color_picker_state` | 只返回是否正在取色 `active` 和本次会话最近去重颜色数 `count`（最多 8 个）。采样和复制均由用户操作。 |
| `desktop_state` | 查询托盘、登录启动与全局快捷键，不更改系统设置。 |

```json
{"id":1,"command":{"op":"collaboration","action":{"op":"create_room","members":[1,2],"title":"评审组"}}}
{"id":2,"command":{"op":"browser","action":{"op":"move_bookmark","url":"https://example.org/","folder":"资料"}}}
{"id":3,"command":{"op":"group_project","id":1,"machine":"办公机","workspace":"演示"}}
{"id":4,"command":{"op":"open_project_tree","id":1}}
```

## 电脑档案、外观与整理

| 命令 | 参数及结果 |
| --- | --- |
| `appearance` / `set_appearance` | 查看或同时设置布尔值 `dark`、语言 `language`。仅支持 `zh-CN`、`en`、`es` |
| `read_settings_json` | 返回当前 `content`、默认 `defaults` 两份 JSON 字符串及 `editing`、`busy`、`external_copy`（已关联外部副本）、`external_preview`（正在预览该副本）。只含版本、主题、语言、侧栏、系统指标、紧凑模式、终端侧栏与配色、事项时间轴，不返回草稿、路径或其他设置。 |
| `validate_settings_json` | 传完整 `content`，返回规范化的 `content`。最大 8 KiB。版本为 1，拒绝缺失、重复、未知字段及类型错误，不接受服务、密钥、路径、命令等额外配置。 |
| `save_settings_json` | 在 `data` 设置页传完整 `content` 和由读取命令取得的原始 `expected`。保存时核对当前偏好并使用事务写入。修改冲突时重新读取。系统选择器、文件导入预览和无覆盖导出仅在界面操作；预览后需手动保存。示例见 [preferences.py](../tests/preferences.py)。 |
| `shortcut_state` | 查看截图和录屏按键。是否注册见 `desktop_state.hotkeys`，截图和录屏页共用全局开关，在设置中改键（默认 Alt+Z、Ctrl+Alt+R） |
| `rename_machine` | 传现有 `name` 和 `new_name`，名称限 1 至 40 字。保留活动档案、目录映射和启动配置，重名会被拒绝。 |
| `prompt_delete_machine` | 传非当前档案 `name` 打开删除确认。只有界面确认后才删除该档案、路径映射和启动配置。保留项目列表及磁盘文件。 |
| `open_project_launcher` | 在项目管理页传已登记项目 `id` 打开启动设置。脚本不能设置程序、参数或启动。界面可按档案修改显示名称、目录和打开方式，点击「保存并启动」后才请求打开。 |
| `project_dialog_state` / `close_project_dialog` | 查询或取消项目设置、档案管理及删除确认。打开时有 `open`、`kind`、`id` 和 `failed`。取消不保存。 |
| `machine_profiles` / `select_machine` | 返回 `profiles` 和当前档案 `active`。选择传 `name`，新建时附 `create:true`，传空名称切回原始路径 |
| `map_project` | 传项目 `id` 和本地目录 `path`，仅对当前档案生效，传 null 取消映射。项目列表的 `mapped` 表示是否使用映射路径 |
| `open_workspace` | 传非空 `name`，以当前路径打开同一工作区内 1 至 64 个项目。返回 `editor_state`，其中 `tree.roots` 为根目录数 |
| `regroup_entries` | 传同类型 `ids` 数组和 `category`，一次移动最多 500 条。空分组移出原分组。有错误时整批回滚 |
| `browser` 的 `zoom` | 整数 `percent` 范围 50 至 200，应用于新旧网页标签 |
| `collaboration` 的 `threads` | `history_members` 列出可接收历史文字的房间成员。权限在界面成员列表设置 |

`list_visible` 的事项和笔记包含 `image_count`。图片内容不进入状态查询。远程文件的 `remote_state` 包含 `offset` 和 `confirming`，批量文件操作的 `file_selection` 包含 `cancelling`。截图留存在 `capture_state.options.keep` 中显示。远程删除、截图留存、CLI 任务启动和工具结果另存均需在界面操作。

```json
{"id":1,"command":{"op":"set_appearance","dark":true,"language":"zh-CN"}}
{"id":2,"command":{"op":"select_machine","name":"办公机","create":true}}
{"id":3,"command":{"op":"open_workspace","name":"演示"}}
{"id":4,"command":{"op":"browser","action":{"op":"zoom","percent":110}}}
```

在 `capture_state` 中，`videos_open` 表示当前结果库展示录屏，`drafts_count` 为该库当前条数。正式实例只列出当前录屏目录中符合原生文件命名和 MP4 文件头的录屏。64 MiB 以内且文件页启用时使用内置播放器，其他情况可点击系统播放。另存不覆盖，删除需确认。

`options.auto_translate` 默认关闭，启用自动 OCR 后需在「保存位置」确认本次运行向指定接口及模型自动发送选区识别文字，可能产生费用。关闭自动 OCR 会取消授权。

## 终端和文件列表

在开启控制协议的同一实例内调用。项目和会话编号分别来自 `list_projects` 与 `list_terminals`。以下编号仅作示例。

```jsonl
{"id":1,"command":{"op":"set_terminal_sidebar","open":true}}
{"id":2,"command":{"op":"select_terminal","id":1}}
{"id":3,"command":{"op":"open_project_files","id":1}}
{"id":4,"command":{"op":"file_browser_state"}}
{"id":5,"command":{"op":"sort_files","column":"modified","descending":true}}
{"id":6,"command":{"op":"list_visible"}}
{"id":7,"command":{"op":"file_history","forward":false}}
```

- `set_terminal_sidebar` 持久保存会话栏偏好。窄窗口仍显示标签。选择已打开的普通终端会切页并聚焦，不启动进程，不发送按键。未知编号会被拒绝。
- `terminal_profiles` 返回本机档案的临时界面状态与持久编号。仅公开 `items[].id`、`items[].shell`、`open`、`sidebar`、`light`、`font_size`、`scrollback`、`editing`、`confirm_delete` 和 `failed`。不返回主机、目录、用户名或档案名称。
- `set_terminal_display` 同时设置 `font_size`（10–24 px）与 `scrollback`（500–10000 行），默认 13 px、3000 行。越界拒绝写入。现有会话按原缓存容量限制回滚，新会话按当前设置分配。每个 `list_terminals` 项的 `git` 布尔值表示是否有本地摘要。`git_status` 只返回暂存、修改、未跟踪、冲突、领先、落后数量，无摘要时为 null。`history_open`、`history_count` 和 `history_paused` 表示历史面板状态、条数和暂停记录状态。命令内容、分支、文件名、路径与剪贴板不通过该查询返回。
- 在终端页可调用 `{"op":"refresh_terminal_git","id":1}`，编号取自当前选中的本地会话。立即返回会话状态，刷新异步完成，之后用 `list_terminals` 查询。未知编号、远程会话、已退出或当前目录未识别时拒绝。历史填入、确认清空和执行命令仅限界面。
- `open_terminal_profiles` 仅在终端页可用。省略 `id` 打开新建表单，提供已登记编号时打开编辑表单。保存、删除、连接和确认 SHA256 主机指纹由用户完成。图形远程文件只支持已信任主机和非交互密钥认证。
- `set_terminal_light` 的布尔值 `light` 设置本机普通终端的浅色或深色主题，不改变应用全局主题。可用 `python tests/terminal_profiles.py` 在临时实例验证，不连接远程服务器。
- 工作台的 `project_view.pinned` 返回常用卡片编号。默认优先取最多三个收藏项目，没有收藏时取默认列表前三项。可按电脑档案自定义或跟随最近打开。搜索或进入收藏页时收起。点项目名称或代码图标打开内置编辑器，成功后记录最近打开时间。分组、启动设置、系统打开目录和移出列表位于「更多操作」。
- `app.call("refresh_project_status")` 逐个读取当前筛选结果的本地 Git 分支，返回 queued 数量，跳过正在读取的项目。轮询 `list_projects` 查看 git.status。文件工具栏的复制当前路径和系统打开文件夹仅由用户点击触发。重命名、删除分别沿用 preview_file_rename 和 preview_recycle 的确认流程。
- `app.call("manage_project_pins")` 打开常用项目草稿，`app.call("set_project_pin", id=1, selected=True)` 按勾选顺序追加项目，设为 False 取消勾选。最多三个，允许清空。用 `project_dialog_state` 查看 ids，`close_project_dialog` 放弃修改。保存或跟随最近打开由用户点击，不影响星标。
- 在文件夹内调用 `app.call("toggle_drive_picker", open=True)` 展开地址栏驱动器选择，传 False 收起。`file_browser_state.drive_picker` 表示是否展开。盘符由用户在界面选择，脚本不能传入根路径。
- 工作台和收藏页可调用 `app.call("sort_projects", order="name")`。default 保留收藏优先，recent 按最近启动，oldest 按最早启动（未启动排最后），name 按显示名称（未命名时用目录名），path 按当前档案路径。两页在本次运行中共享排序。用 `project_view` 查询 order 和筛选后的有序 ids，`list_visible` 同步排序，`list_projects` 仍返回完整默认列表。
- 进入目录后用 `app.call("filter_files", filter="documents")` 筛选。支持 all、folders、files、documents、images、media、archives、code，按扩展名分类，不读取正文。条件与名称搜索叠加，切换时返回第一页，并移除不在当前页的选择。每个标签独立保存 filter，使用 `file_browser_state` 查询。count 仍是目录总数。
- `file_selection` 增加 folders、file_bytes 和 unknown_sizes。只汇总选中文件的已知字节数，文件夹不递归计入，无法读取大小的文件单独计数。
- `open_project_files` 接受已登记项目编号。轮询 `file_browser_state` 等待 loading 为 false，再查 state.error 和 list_visible。count 为目录总条数。读取失败保留上次目录。
- 文件页的 `sort_files` 支持 name、modified、type、size。Windows 名称和类型按界面语言比较，数字按数值排序。目录优先，缺失值排在同组末尾，排序从第一页开始。读取中或预览时不可排序。
- `file_history` 仅切换文件页已经成功读取的目录，最多记录 64 项。back 和 forward 表示各方向是否有记录。越界、读取中和批量处理时拒绝切换。新开不同目录会清除前进历史。
- 脚本测试见 [tools.py](../tests/tools.py)。真实 CMD 的焦点切换见 [integration.rs](../src/workspace/terminal/integration.rs)。

## 文件夹收藏和改名预览

在文件页打开目录并等待读取完成。以下示例假设当前目录中有 src 子目录和 README.md 文件。示例中的收藏设置会在当前实例保存。使用临时数据库测试可避免改动个人收藏。

```jsonl
{"id":1,"command":{"op":"set_folder_favorite","favorite":true}}
{"id":2,"command":{"op":"set_folder_favorite","child":"src","favorite":true}}
{"id":3,"command":{"op":"manage_folder_favorites"}}
{"id":4,"command":{"op":"file_names_state"}}
{"id":5,"command":{"op":"cancel_file_names"}}
{"id":6,"command":{"op":"preview_file_rename","names":["src","README.md"]}}
{"id":7,"command":{"op":"cancel_file_names"}}
```

- set_folder_favorite 省略 child 时作用于当前目录。child 必须是已读取的直接子目录名。favorite 为 false 可移除收藏，重复设置不会重复添加。
- manage_folder_favorites 打开现有收藏的编辑弹窗。改名、排序、移除在点击保存后一起生效，不改变磁盘目录。
- preview_file_rename 接收 1 至 500 个不同的现有名称，按列表顺序打开编辑弹窗。新名称和最终保存只在窗口中操作。取消编辑可用 cancel_file_names，执行中只能在界面请求停止。
- file_names_state 返回收藏数量 favorites、当前目录是否已收藏 current、编辑模式 mode（favorites、rename 或 null）、行数 rows 和忙碌标记 busy。编辑期间 list_visible 不显示后台文件列表。

## 文件夹标签和系统状态

以下请求在同一个临时实例内执行。示例假定初始标签编号为 1，新标签编号为 2。实际脚本读取返回值中的 active 和 ids。

```jsonl
{"id":1,"command":{"op":"navigate","page":"files"}}
{"id":2,"command":{"op":"file_tabs"}}
{"id":3,"command":{"op":"new_file_tab"}}
{"id":4,"command":{"op":"select_file_tab","id":1}}
{"id":5,"command":{"op":"close_file_tab","id":2}}
{"id":6,"command":{"op":"system_metrics"}}
{"id":7,"command":{"op":"set_system_metrics","visible":false}}
```

- 标签命令不返回目录路径。新标签显示此电脑，关闭最后一个标签后自动创建空标签。切换后等待 file_browser_state.loading 变为 false 再操作。非文件页、读取中、预览、编辑名称和批量操作期间拒绝变更标签。
- 在「此电脑」调用 `app.call("refresh_file_drives")`，轮询 `app.call("file_drives")`，等 `loading` 为 false 后检查 `failed`。每个 `drives` 条目含盘符 `id`、类型 `kind`、`available_bytes`、`total_bytes` 和 `low_space`。容量未知时字节数为 null，不标为低空间。脚本不返回卷标。用 `app.call("search", text="C:")` 筛选，匹配的盘符见 `visible_ids`。传空字符串恢复全部。离开此电脑后 `open` 为 false，列表为空，刷新请求会被拒绝。见 [drives.py](../tests/drives.py)。
- `system_metrics` 返回 visible、cpu_percent、cpu_temperature_c、memory_used、memory_total、disk_percent、download_bps、upload_bps。内存按字节，速度按字节每秒。Windows 温度按摄氏度，读取本机 LibreHardwareMonitor 或 OpenHardwareMonitor 提供的 CPU 传感器，优先封装温度，其次最高核心温度。无法读取时对应字段为 null。调用 `app.call("set_system_metrics", visible=False)` 清空并暂停采样，传 True 恢复。见 [metrics.py](../tests/metrics.py)。

## 跨标签文件剪贴板

文件剪贴板只在当前实例内使用，独立于系统文字剪贴板。文件列表获得焦点后可用 Ctrl+C、Ctrl+X、Ctrl+V，F2 改名，Delete 进入回收确认，Esc 取消选择，F5 刷新，Alt 加方向键导航，Ctrl+Shift+N 新建文件夹。

下面假定当前目录有 README.md，另一文件夹标签编号为 2。切换后轮询 file_browser_state 等待 loading 为 false 并检查 state.error。

```jsonl
{"id":1,"command":{"op":"stage_files","names":["README.md"],"cut":false}}
{"id":2,"command":{"op":"select_file_tab","id":2}}
{"id":3,"command":{"op":"file_browser_state"}}
{"id":4,"command":{"op":"preview_paste"}}
{"id":5,"command":{"op":"file_clipboard"}}
{"id":6,"command":{"op":"clear_file_clipboard"}}
```

- stage_files 接收当前目录中不重复的直接子项名，cut 为 true 时标记剪切。拒绝空列表、未知名称和路径。只记录来源路径，暂不写入磁盘。
- preview_paste 打开居中弹窗，列出来源、目标及同名项。按 Esc 或取消后返回文件列表并保留剪贴板。clear_file_clipboard 关闭预览并清空实例内的文件剪贴板。执行期间拒绝清空。
- file_clipboard 返回 count、cut、preview、skipped、busy、checking、merges、conflicts、replacing，不包含本机路径。实际操作须由用户在窗口中确认。复制成功保留剪贴板，剪切成功清空。若选择跳过同名项，被跳过的文件保留在原处。
- 跨目录粘贴时同名文件夹会合并。等待 checking 为 false，确认 preview 仍为 true 后检查 merges、conflicts 和 replacing。默认保留两份，自动追加编号。脚本只能选择跳过或保留两份。替换仅允许用户在弹窗中明确选择并确认，不能用文件替换目录。

在上例第 4 步后、第 6 步清空前，如果 README.md 同名，可以调用 `set_paste_conflict` 切换单个同名项的处理方式。name 是相对于来源目录的冲突路径，嵌套时使用 Windows 反斜杠，skip 为 true 时跳过，false 时保留两份。未预览、未知名称或没有冲突时会拒绝请求。列表空白处右键可新建文件和文件夹、粘贴、复制当前路径或刷新。

```jsonl
{"id":7,"command":{"op":"set_paste_conflict","name":"README.md","skip":true}}
{"id":8,"command":{"op":"file_clipboard"}}
```

## ZIP 压缩和解压

在文件管理中进入目标目录，选中文件或文件夹后使用右键菜单或选中操作栏。选择多个项目会在原目录为每项各建一个 ZIP。解压时选择 ZIP 文件，每个压缩包生成一个以文件名去掉末尾 .zip 为名的目录。确认前可核对输出，若目标已存在，请取消并先处理同名项。

```jsonl
{"id":1,"command":{"op":"preview_archive","names":["src","README.md"],"extract":false}}
{"id":2,"command":{"op":"archive_state"}}
{"id":3,"command":{"op":"cancel_archive"}}
{"id":4,"command":{"op":"preview_archive","names":["资料.zip"],"extract":true}}
```

脚本可以打开预览、查询、取消预览或请求停止运行中的 ZIP 任务。names 是当前目录内互不重复的子项名称，extract 为 true 时只接受 ZIP 文件。最终执行需要点击弹窗确认。运行时调用 cancel_archive 请求停止，等待 running 为 false。archive_state 返回 preview、extract、count（预览时选择的项数）、running、completed、total、failed。completed 和 total 按选中项目计数。bytes 和 total_bytes 按未压缩数据的字节数计算，统计期间 total_bytes 为 null。cancelled 表示任务已停止，failed 表示出错。字节数达到总数后仍须等待输出提交。停止或失败后，已完成项保留，未完成项清理临时输出。拒绝链接和越界路径。成功与拒绝示例见 [tools.py](../tests/tools.py)。

### Windows 回收站

在文件管理页面调用。打开和刷新异步执行，轮询 `recycle_bin_state` 直到 `loading` 为 false，再检查 `failed`。`count` 和 `matched` 分别表示总数和筛选结果数，`confirming` 表示正在确认单项还原。关闭后恢复文件夹和原搜索词。

```jsonl
{"id":1,"command":{"op":"open_recycle_bin"}}
{"id":2,"command":{"op":"recycle_bin_state"}}
{"id":3,"command":{"op":"search","text":"报告"}}
{"id":4,"command":{"op":"refresh_recycle_bin"}}
{"id":5,"command":{"op":"close_recycle_bin"}}
```

状态响应不返回路径、文件名和 Shell 标识。回收站内 `list_visible` 返回空数组。还原和清空仅允许通过界面执行。临时数据库不会隔离系统回收站。窗口截图仍会包含屏幕上显示的文件信息。

### 表格和文档预览与编辑

双击支持的 XLSX、XLS（BIFF8）、CSV 或 TSV 直接进入网格编辑器，Ctrl+S 写回原件，首次保存保留 .bak。显式 preview_office 仍打开连续滚动预览。可编辑时使用 edit_office 进入网格，保存仍由用户完成。

在文件页用「新建文件」选择 Word 或 Excel，或通过已有新建对话框指定 .docx / .xlsx 文件名。用户在界面确认后创建有效的空白文档。打开预览后等待加载结束，`office_preview_state.editable` 为 true 时可调用 `{"op":"edit_office"}`，成功返回 `{"editing":true}`，进入编辑器，保存由用户在界面完成。系统应用只能从界面启动。

从所在文件夹预览文档后，若 `copy_format` 返回 .docx 或 .xlsx，可调用 `{"op":"prepare_office_copy"}`。返回 pending 和 extension，仅打开命名窗口，用户确认后才创建新文件。用 `cancel_file_names` 取消。仅复制正文或当前表的文本值，不保留图片、样式、公式或其他工作表。截断的预览、超出范围的单元格和包含制表符或换行的单元格不支持复制。

在文件管理的当前列表页，按精确文件名调用 `preview_office`。仅接受可见的普通文件，不接受任意路径。支持 XLS、XLSX、XLSM、XLAM、XLSB、ODS、CSV、TSV、DOCX 和 ODT。CSV 或 TSV 右键可选择「用代码编辑器打开」编辑原始文本。

```jsonl
{"id":1,"command":{"op":"preview_office","name":"项目清单.xlsx"}}
{"id":2,"command":{"op":"office_preview_state"}}
{"id":3,"command":{"op":"select_worksheet","index":1}}
{"id":4,"command":{"op":"office_preview_state"}}
{"id":5,"command":{"op":"close_office_preview"}}
```

打开或切表后轮询状态，等待 `loading` 为 false 且 `failed` 为 false。只有 `workbook.sheets` 大于 1 时才有第二张工作表。`index`、`first_row` 和 `first_column` 从 0 开始，行列数量仅统计预览范围。`truncated` 表示已截断。状态不包含正文和单元格内容。窗口截图仍可能包含这些内容。关闭后 `open` 为 false。

### Windows PDF 预览

复用 `preview_office` 和 `close_office_preview`。打开或请求翻页后轮询 `office_preview_state`，等待 `loading` 为 false 并检查 `failed`。`pdf` 提供当前页 `page`、总页数 `pages`、缩放百分比 `zoom`。页码从 1 开始，缩放范围为 50 到 300，100 对应打开时的适合宽度。只显示当前页，无法交互填写表单或输入密码。

```jsonl
{"id":1,"command":{"op":"preview_office","name":"项目概览.pdf"}}
{"id":2,"command":{"op":"office_preview_state"}}
{"id":3,"command":{"op":"set_pdf_view","page":2,"zoom":125}}
{"id":4,"command":{"op":"office_preview_state"}}
{"id":5,"command":{"op":"close_office_preview"}}
```

### 音视频预览

在文件列表选择普通文件。使用 `preview_office` 打开，轮询 `office_preview_state` 直到 `loading` 为 false。`failed` 为 true 时检查格式和编码。`video` 区分视频和音频，`media` 包含 ready、playing、failed、duration 和 position。时间单位为秒。打开后默认暂停。只在用户需要时播放。

```jsonl
{"id":1,"command":{"op":"preview_office","name":"静音样例.wav"}}
{"id":2,"command":{"op":"office_preview_state"}}
{"id":3,"command":{"op":"control_media","position":3,"playing":true}}
{"id":4,"command":{"op":"control_media","playing":false}}
{"id":5,"command":{"op":"close_office_preview"}}
```

`control_media` 至少提供一个字段。position 范围为 0 到 duration。播放命令异步生效，请再次查询状态。支持的扩展名有 MP3、WAV、FLAC、AAC、M4A、OGG、OGA、OPUS、MP4、M4V、MOV、WebM、OGV 和 MKV。可播放的编码取决于本机 WebView2。单个文件最多 64 MiB，关闭或离开文件管理会停止播放。集成测试见 [media.py](../tests/media.py)。

### 新建、回收与目录导航

文件管理列表获得焦点后，Ctrl+N 新建文件，Ctrl+Shift+N 新建文件夹。Enter 在新建弹窗中提交，在列表中打开单个选中项。Ctrl+L 编辑地址，输入完整的文件夹路径后按 Enter，Esc 取消。Ctrl+F 聚焦当前目录搜索。右键文件可用系统应用打开，右键空白处可在资源管理器打开目录。外部应用启动和手输路径仅通过界面提供。

```jsonl
{"id":1,"command":{"op":"preview_file_create","directory":false,"name":"项目说明.md"}}
{"id":2,"command":{"op":"file_names_state"}}
{"id":3,"command":{"op":"cancel_file_names"}}
{"id":4,"command":{"op":"preview_file_create","directory":true}}
{"id":5,"command":{"op":"cancel_file_names"}}
{"id":6,"command":{"op":"preview_recycle","names":["草稿.txt","旧资料"]}}
{"id":7,"command":{"op":"file_selection"}}
{"id":8,"command":{"op":"cancel_recycle"}}
```

新建时 name 可省略。仅允许当前目录中的单个合法名称，拒绝同名条目。file_names_state 的 mode 为 create_file 或 create_folder。创建成功后选中新项目，只有搜索条件会隐藏新项目时才清空搜索。回收预览只接受当前目录已列出的直接子项，file_selection 的 confirming 表示正在等待确认。取消保留选择。脚本无法提交创建或回收。测试见 [file_dialogs.py](../tests/file_dialogs.py)。

### 图片预览

滚轮围绕指针缩放，按住左键拖动查看。调用 `{"op":"edit_photo","action":"right"}` 顺时针旋转 90°，也可用 left、mirror、mono、lighter、darker、reset 左转、水平镜像、转黑白、提亮、调暗或还原。轮询 `photo_preview_state` 至 loading 为 false，edited 表示已应用编辑。切图或关闭会丢弃未保存的修改。仅界面可在原目录保存完整分辨率的 PNG 副本，自动编号，不覆盖已有文件。缩放和平移不影响导出。

在文件列表中双击 PNG、JPEG 或 WebP，或调用 `preview_photo(name="01.png")`。只接受当前页可见的文件名，预览不设文件大小或像素数上限，实际可打开的尺寸受解码器、内存和显卡约束。按左右方向键或调用 `move_photo(next=True)`、`move_photo(next=False)` 在本页筛选后的图片之间切换。到达首尾时停止。损坏的图片可以跳过。

轮询 `photo_preview_state`，通过 `open`、`loading`、`failed`、从零开始的 `index`、`count`、`width`、`height` 和 `zoom` 读取状态。`set_photo_zoom(percent=125)` 支持 25 至 400 的整数，0 表示适应窗口。切图时恢复适应窗口。Esc 或 `close_photo_preview` 返回列表。测试见 [photo.py](../tests/photo.py)。

### 文件列表打开与选择

双击、选中一项后按回车、右键「打开」使用相同规则。文件夹在当前标签打开。EXE、快捷方式、压缩包和 PPTX 等由 Windows 打开。支持的图片、PDF、表格、DOCX、ODT 和音视频使用内置预览。文本、代码和可识别的无扩展名文本使用内置编辑器。其他无法识别为文本的文件交给系统默认应用。常见脚本如 BAT、CMD、PS1、JS、PY 解码失败时显示错误，避免自动执行。

右键「用系统应用打开」使用系统默认程序，右键「打开方式…」可在 Windows 中选择其他应用。图片、文档、表格、PDF 和音视频的预览工具栏也提供「用系统应用打开」。预览失败时保留该入口，由用户决定是否切换应用。Windows 返回没有关联程序时弹出应用选择窗口，其他启动错误在界面提示。脚本控制协议和编辑器文件树不会通过上述规则启动外部程序。

单击文件或文件夹只选中当前行，双击打开。点击工具栏「多选」显示复选框，单击复选框或按住 Ctrl 单击行可增减项目。Shift 单击连续选择，Ctrl+Shift 单击追加一段范围。列表获得焦点后，Ctrl+A 或表头复选框选择当前结果页，最多 100 项。再次点击已勾选的表头可取消全选。上下方向键、Home 和 End 移动到本页的相应行，配合 Shift 扩展或收缩选择。按住鼠标左键拖动框选，按住 Ctrl 拖动可保留原选择。Esc 清空选择。

```jsonl
{"id":1,"command":{"op":"list_visible"}}
{"id":2,"command":{"op":"select_files","names":["项目说明.md","设计稿"]}}
{"id":3,"command":{"op":"select_page_files"}}
{"id":4,"command":{"op":"file_selection"}}
{"id":5,"command":{"op":"select_files","names":[]}}
```

select_files 替换现有选择，只接受 list_visible 当前页中不重复的名称。空数组清空选择。筛选、排序、翻页后只保留仍在当前结果页的项目。选择本身不触发文件写入或回收。示例与拒绝路径见 [selection.py](../tests/selection.py)。

### 重新读取当前文本

发送 `{"id":1,"command":{"op":"reload_editor"}}`。按返回的标签 ID 在 `editor_state.tabs` 中轮询。`confirm_reload` 表示正在等待用户确认，`reloading` 表示正在读取。两者均为假后，`reload_ok` 为 true 表示已替换，为 false 表示读取失败或期间有新编辑，为 null 表示未执行或取消。标签消失时停止轮询。接口不接收文件路径，也不返回正文。

### 项目分支示例

在已登记 Git 项目的临时实例中可按下列方式预选分支。脚本不会执行切换。

```python
import time

app.call("navigate", page="workbench")
app.call("open_project_branches", id=project_id)
for _ in range(100):
    state = app.call("project_branches")
    if not state["open"] or not state["loading"]:
        break
    time.sleep(0.05)
if state["open"] and not state["loading"] and not state["failed"]:
    rows = app.call("filter_project_branches", text="release")["rows"]
    target = next((row for row in rows if not row["disabled"]), None)
    if target:
        app.call("select_project_branch", reference=target["reference"])
```

刷新列表只重新读取本地引用。分支切换使用 Git 的常规工作区保护，不强制覆盖文件，不自动暂存或提交。切换完成后会刷新项目分支和已展开的目录树。编辑器中已打开的文件保留原内容，可通过 Ctrl+R 重新读取。

### 跨模块操作

在文件管理当前页选中目录后，可按以下顺序加入工作区。读取目录时轮询 `editor_state.tree.loading`。点击文件打开并等待 `ready` 后，再调用编辑器工具。

```python
app.call("select_files", names=["core", "protocol"])
app.call("add_selected_folders_to_editor")
# 在界面打开文本文件后执行
app.call("set_editor_wrap", enabled=True)
app.call("set_editor_search", open=True)
```

例如 `app.call("review_project_changes", action="stage", index=1)` 打开当前页第一项的暂存确认。`app.call("review_project_changes", action="cancel")` 取消。状态 `project_branches.status` 中的 `review` 为待确认操作或 null，`writing` 表示执行中，`write_ok` 是本次结果或 null，`can_stage_all` 和 `can_commit` 表示能否打开对应确认。暂存全部和提交覆盖筛选外项目，确认页可翻页核对。仅在本地分支上操作，有冲突、进行中的合并、变基或暂存区已变化时拒绝写入。先保存编辑器草稿。提交说明在界面填写 1 至 4000 字，提交保留仓库钩子，不主动推送。窗口截图可能包含路径和说明。

`project_branches.status` 含 `staged`、`modified`、`untracked`、`conflicts` 和 `upstream`、`ahead`、`behind`。读取失败时为 null。未跟踪项按文件计数，已暂存后又修改的文件会同时计入两种状态。只返回统计，不暴露改动文件名和正文。`fetching` 表示正在获取，`fetch_ok` 为上次手动获取的结果，未执行时为 null。仅点击弹窗中的「获取远程更新」才会联网，不自动合并。关闭弹窗不会取消已启动的 Git 进程。

CMD 直接输入模式支持在 Git 仓库根目录补全 switch、checkout、branch、branch -d、merge、rebase、diff、show、log 的分支参数，以及指定远程名后的 pull 和 push。反复按 Tab 循环，继续输入会使旧查询失效。只有界面能向会话发送按键。

### 快进更新

用户在分支弹窗点击「获取远程更新」后，若当前本地分支只落后、不领先，且没有暂存、未暂存或冲突的已跟踪改动，可点击「快进更新」。这一步使用已获取的上游提交，不再次联网。执行前复核当前分支、本地和上游提交以及编辑器草稿。Git 遇到分叉或覆盖冲突会拒绝操作，不创建合并提交，不自动暂存草稿。

脚本通过 `project_branches.status.can_advance` 查询 Git 是否满足快进条件，通过 `advancing` 和 `advanced` 查看执行和结果。`switching` 在分支切换或快进期间均为真。两项写操作都保留界面确认。
