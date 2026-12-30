# 旧版功能和命令核对清单

按[旧版功能和命令基线](../tests/legacy.json)逐项登记。执行 python tests/parity.py 检查漏项。此检查只验证清单覆盖。旧命令名用于定位原逻辑，新脚本使用[独立协议](automation.md)。同一个用户操作可以对应多个底层命令。

每项应核对入口、正常结果、出错后的恢复方式、快捷键和重启后的状态。纯前端交互另见[功能对照](parity.md)。清单按源码记录入口和差异。未注明测试的条目仅说明实现情况，验收范围见[功能对照](parity.md#验收范围)。原生 AI 页使用设置中的模型，与宠物共享会话。原有 AI 协作页保留，暂停迁移对齐。独立 Codex 页和会话管理已关闭，不迁移、不删除旧会话文件。协作角色仍可选择已安装的 CLI。

| 来源 | 旧版标识 | 模块 | 状态 |
| --- | --- | --- | --- |
| feature | `aiChat` | AI 聊天与内容助手 | 原生 AI 页与宠物共享文本会话。旧版内容助手预填 AI 页草稿，协作对齐暂缓 |
| feature | `codexChats` | Codex 项目与会话 | 独立入口已移除，不迁移 |
| feature | `todo` | 事项 | 日程、层级、分组、排序、筛选、批量与提醒草稿 |
| feature | `note` | 笔记 | 文字、图片、标签、分组、搜索和批量整理 |
| feature | `project` | 项目 | 本机电脑档案、项目入口、多根工作区和 Git 操作，外部启动待实机验收 |
| feature | `terminalSessions` | 本地终端与 SSH | 多会话、档案、配色、命令建议及远程文件。真实主机待验收 |
| feature | `localFiles` | 本机文件 | 目录标签、收藏、选择、粘贴、压缩、预览和回收站，见下方文件命令 |
| feature | `webTabs` | 网页标签 | WebView2 标签、历史和书签。集成测试状态见功能对照 |
| feature | `codeWorkspace` | 本地项目编辑 | 多根工作区、文本查找替换、冲突检测和保存，见下方编辑器命令 |
| feature | `screenshot` | 截图 | 框选、标注、本地 OCR、贴图和 PNG 草稿，待实机验收 |
| feature | `recording` | 录屏 | MP4 选区录制及暂停、继续、停止，待实机验收 |
| feature | `calculator` | 计算器 | 应用页内置计算器 |
| feature | `reminder` | 提醒 | 倒计时、定时、编辑、暂停、延后与确认留档 |
| feature | `colorPicker` | 取色 | 屏幕放大采样、复制和最近色块，待实机验收 |
| feature | `screenOff` | 一键灭屏 | 界面二次确认，未执行真实灭屏 |
| feature | `drawing` | 绘画 | 画板、PNG 导出与未导出关闭确认 |
| feature | `diskCleanup` | 磁盘管理 | 应用页磁盘管理，按固定盘查看容量与清理预览 |
| cmd | `take_requested_page` | 窗口和系统 | 已接入 --assistant-page 选择可见栏目或筛选应用入口，不自动执行工具。脚本可用 navigate 选页 |
| cmd | `system_metrics` | 窗口和系统 | 已测状态开关及内存采样，有传感器时显示 CPU 温度 |
| cmd | `browser_navigate` | 浏览器 | 见 browser.md 原生浏览器、书签及脚本协议 |
| cmd | `browser_present` | 浏览器 | 地址建议浮层与加载指示不改变网页高度，弹窗请求经确认后在新标签打开 |
| cmd | `browser_action` | 浏览器 | 见 browser.md 原生浏览器、书签及脚本协议 |
| cmd | `browser_location` | 浏览器 | 见 browser.md 原生浏览器、书签及脚本协议 |
| cmd | `browser_close` | 浏览器 | 见 browser.md 原生浏览器、书签及脚本协议 |
| cmd | `browser_bookmarks` | 浏览器 | 见 browser.md 原生浏览器、书签及脚本协议 |
| cmd | `browser_create_bookmark_folder` | 浏览器 | 见 browser.md 原生浏览器、书签及脚本协议 |
| cmd | `browser_save_bookmark` | 浏览器 | 见 browser.md 原生浏览器、书签及脚本协议 |
| cmd | `files_list` | 文件管理 | 目录读取与四列排序已测，Windows 按界面语言进行数字自然排序 |
| cmd | `files_locations` | 文件管理 | 已接入常用目录、驱动器筛选、容量提示、刷新和标签，移动设备热插拔待实机验收 |
| cmd | `files_recycle_bin` | 文件管理 | 已接入 Shell 枚举和搜索分页，模拟数据已测 |
| cmd | `files_restore_recycled_item` | 文件管理 | 已接入单项确认及 Shell 还原，真实还原待验收 |
| cmd | `files_empty_recycle_bin` | 文件管理 | 已接入 Windows 全盘清空确认，真实清空待验收 |
| cmd | `files_create_folder` | 文件管理 | 已测当前目录弹窗创建、自动选中和取消 |
| cmd | `files_create_file` | 文件管理 | 已测 Enter 创建、重名和非法名称拦截 |
| cmd | `files_rename` | 文件管理 | 单项及批量改名已接入，已测互换、冲突和占用回滚 |
| cmd | `files_open` | 文件管理 | 已接入右键系统打开和资源管理器入口，外部应用待实机验收 |
| cmd | `files_preview_data` | 文件管理 | 图片、表格及 Windows PDF 预览，PDF 翻页和缩放已测，已测 WAV 和 WebM 播放、损坏媒体提示 |
| cmd | `files_preview_workbook` | 文件管理 | 已接入工作簿预览与切表，XLSX 位置和缓存值已测 |
| cmd | `files_preview_document` | 文件管理 | 已接入 DOCX 和 ODT 正文预览，DOCX 已测 |
| cmd | `files_validate_selection` | 文件管理 | 已接入系统选择器结果校验，已测重复、类型不符和路径失效 |
| cmd | `files_validate_save` | 文件管理 | 已接入保存目标校验，拒绝非法名称、无效目录和已有目标 |
| cmd | `files_paste_preview` | 文件管理 | 已测同名逐项跳过、保留两份、递归预览和取消 |
| cmd | `files_paste` | 文件管理 | 已测替换、合并、保留两份、跳过同名和取消 |
| cmd | `files_recycle` | 文件管理 | 已测单项和批量确认弹窗及取消，实际回收待隔离环境验收 |
| cmd | `files_archive` | 文件管理 | 已测 ZIP 往返、重名、取消及非法路径，已接入字节进度和中途停止 |
| cmd | `system_apps_list` | 系统应用 | 原生列表、搜索、图标及分页 |
| cmd | `system_apps_action` | 系统应用 | 打开、系统设置及注册卸载确认，启动需界面点击 |
| cmd | `code_editor_open_folder` | 编辑器 | 多根工作区，恢复上次访问的已打开项目标签 |
| cmd | `code_editor_list` | 编辑器 | 懒加载目录与刷新，新建后展开父目录 |
| cmd | `code_editor_read` | 编辑器 | 8 MiB 文本上限，分块读取，保留 BOM、编码和首处换行 |
| cmd | `code_editor_create` | 编辑器 | 系统保存框，默认所选目录，拒绝覆盖 |
| cmd | `code_editor_save` | 编辑器 | 保存前两次核验原始字节，同目录临时文件提交 |
| cmd | `terminal_load` | 终端 | SQLite 档案，运行中会话仅保留在内存 |
| cmd | `terminal_save_profile` | 终端 | SSH 别名或地址和端口、CMD、PowerShell，通过界面保存 |
| cmd | `terminal_delete_profile` | 终端 | 界面二次确认，不关闭现有会话 |
| cmd | `terminal_forget_secret` | 终端 | 不保存认证秘密，无需清除 |
| cmd | `terminal_save_preferences` | 终端 | 持久化侧栏、深浅主题、字号和回滚行数，扩大缓存需新建会话 |
| cmd | `terminal_open` | 终端 | 已测 CMD，其他会话待验 |
| cmd | `terminal_git_status` | 终端 | 本地 CMD 与 PowerShell 标准提示符识别目录，后台读取 Git 分支和变更摘要 |
| cmd | `terminal_git_branches` | 终端 | CMD 直接输入模式异步分支补全 |
| cmd | `terminal_write` | 终端 | PTY 直接输入、本地行输入，脚本无写入接口 |
| cmd | `terminal_resize` | 终端 | 按可用画面同步终端行列并更新 PTY |
| cmd | `terminal_ack` | 终端 | PTY 输出使用容量为 64 的有界通道控制积压，无网页逐条回执 |
| cmd | `terminal_close` | 终端 | 运行中二次确认，支持直接输入时 Ctrl+Shift+W |
| cmd | `terminal_probe_host` | 终端 | 交互式 OpenSSH 核对 SHA256 指纹，待真实主机验收 |
| cmd | `terminal_trust_host` | 终端 | OpenSSH 手动确认，主机密钥变化拒绝连接，禁止脚本代答 |
| cmd | `terminal_file_action` | 终端 | 图形 SFTP 列目录、建目录、改名及确认删除单个文件，限可信主机 |
| cmd | `terminal_transfer` | 终端 | 单文件上传和下载，拒绝覆盖。协议样例覆盖部分操作，真实传输待验收 |
| cmd | `terminal_cancel_transfer` | 终端 | SFTP 传输层支持取消，操作超时为 300 秒。取消上传后远端可能有未完成文件，真实主机待验收 |
| cmd | `terminal_ai_run` | 终端 | CMD 与 PowerShell 可按输入的需求生成单行建议及风险说明 |
| cmd | `terminal_ai_cancel` | 终端 | 可放弃返回的建议，生成中尚无主动取消 |
| cmd | `terminal_ai_approve` | 终端 | 审阅后填入命令框，由用户回车执行 |
| cmd | `timed_tasks` | 提醒 | 提醒页列出定时、倒计时和历史状态 |
| cmd | `add_timed_task` | 提醒 | 界面确认新增，支持从事项预填指定时间提醒 |
| cmd | `update_timed_task` | 提醒 | 弹窗修改原任务的时间、内容和屏幕提醒开关 |
| cmd | `change_timed_task` | 提醒 | 支持暂停、继续、延后 5 分钟和确认 |
| cmd | `close_reminder_alert` | 提醒 | 主窗横条或独立提醒窗可确认、延后并关闭 |
| cmd | `animate_reminder_alert` | 提醒 | 独立提醒窗入场动画，多屏与减少动态效果待实机验收 |
| cmd | `read_settings_file` | 设置和备份 | 从原生数据库读取可移植界面偏好，生成版本化 JSON |
| cmd | `backup_database_now` | 设置和备份 | 正式实例手动快照。每天首次启动另存自动快照，保留最近 7 份 |
| cmd | `open_database_backups` | 设置和备份 | 系统资源管理器打开备份目录，临时实例禁用 |
| cmd | `open_todo_images_folder` | 设置和备份 | 图片存入 SQLite，未提供独立图片文件夹 |
| cmd | `export_database` | 设置和备份 | 系统保存框导出完整原生数据库副本，拒绝覆盖 |
| cmd | `preview_database_import` | 设置和备份 | 校验数据库完整性与结构，展示事项、笔记、项目及提醒数量 |
| cmd | `discard_database_import` | 设置和备份 | 可取消预览或撤销待恢复的副本 |
| cmd | `queue_database_import` | 设置和备份 | 用户确认后排队，下一次启动先备份当前库再恢复 |
| cmd | `take_database_import_result` | 设置和备份 | 在设置页显示启动恢复结果，可查询失败与排队状态 |
| cmd | `validate_settings_json` | 设置和备份 | 校验版本、字段及界面偏好值，导入先预览 |
| cmd | `save_settings_json` | 设置和备份 | 原生数据库保存界面偏好，可撤销上一次保存 |
| cmd | `reveal_settings_file` | 设置和备份 | 可打开偏好副本目录，正式偏好保存在原生数据库 |
| cmd | `open_settings_external` | 设置和备份 | Windows 记事本打开独立 JSON 副本，重新加载后预览，手动保存前复核修改冲突 |
| cmd | `ai_settings` | 模型和内容工具 | 原生 AI 使用独立模型配置，脚本仅列出 ID 和名称 |
| cmd | `ai_list_models` | 模型和内容工具 | 在配置草稿里按需拉取服务端模型列表，支持分页选择或手填 ID |
| cmd | `ai_test_connection` | 模型和内容工具 | 用户点击后发送固定短消息，支持取消，可能产生费用。测试不保存配置 |
| cmd | `ai_save_settings` | 模型和内容工具 | 在界面编辑兼容 Chat Completions 的服务，正式库密钥使用 Windows DPAPI |
| cmd | `ai_select_model` | 模型和内容工具 | 设置和原生 AI 页可切换共享模型 |
| cmd | `ai_delete_model` | 模型和内容工具 | 界面确认删除本地配置及密钥，环境变量项不可删除 |
| cmd | `ai_generate` | 模型和内容工具 | 原生文本会话支持流式和普通 JSON 回复，协作另行保留 |
| cmd | `ai_workspace_load` | AI 协作 | 保留原生协作页，旧版逐项对齐暂缓 |
| cmd | `ai_workspace_save_contact` | AI 协作 | 保留原生协作页，旧版逐项对齐暂缓 |
| cmd | `ai_workspace_save_conversation` | AI 协作 | 保留原生协作页，旧版逐项对齐暂缓 |
| cmd | `ai_workspace_delete` | AI 协作 | 保留原生协作页，旧版逐项对齐暂缓 |
| cmd | `ai_workspace_run` | AI 协作 | 保留原生协作页，旧版逐项对齐暂缓 |
| cmd | `ai_workspace_cancel` | AI 协作 | 保留原生协作页，旧版逐项对齐暂缓 |
| cmd | `ai_workspace_approve` | AI 协作 | 保留原生协作页，旧版逐项对齐暂缓 |
| cmd | `ai_cli_detect` | CLI 和 Codex | 协作仅调用已安装的 CLI，未接入独立安装状态面板 |
| cmd | `ai_codex_threads` | CLI 和 Codex | 独立入口已移除，不迁移 |
| cmd | `ai_codex_history` | CLI 和 Codex | 独立入口已移除，不迁移 |
| cmd | `ai_codex_run` | CLI 和 Codex | 独立入口已移除，不迁移 |
| cmd | `ai_codex_control` | CLI 和 Codex | 独立入口已移除，不迁移 |
| cmd | `ai_codex_desktop` | CLI 和 Codex | 独立入口已移除，不迁移 |
| cmd | `ai_cli_install` | CLI 和 Codex | 未接入自动安装，协作使用 CLI 前需自行安装与登录 |
| cmd | `ai_cli_open` | CLI 和 Codex | 未迁移旧版直接打开 CLI 的专用入口 |
| cmd | `ai_cancel` | 模型和内容工具 | 原生 AI 可停止当前请求，协作任务使用独立控制 |
| cmd | `ai_sessions` | 模型和内容工具 | 原生 AI 与宠物共享会话列表，消息每页最多 20 轮 |
| cmd | `ai_save_session` | 模型和内容工具 | 已完成对话保存在本机数据库，输入草稿仅保留在内存 |
| cmd | `ai_delete_session` | 模型和内容工具 | 原生 AI 页二次确认后删除本机会话 |
| cmd | `ai_image` | 模型和内容工具 | 原生 AI 仅发送文字，未接入旧版图片附件读取 |
| cmd | `ai_replace_note` | 模型和内容工具 | 润色生成 AI 页草稿，未接入核对原文后替换笔记 |
| cmd | `ai_add_todos` | 模型和内容工具 | 拆解生成 AI 页草稿，未接入按选中结果批量创建事项 |
| cmd | `list_todos` | 事项和笔记 | 事项列表支持日程、完成状态、星标、逾期和标签筛选 |
| cmd | `list_todo_tags` | 事项和笔记 | 事项和笔记分别维护标签库，提供无标签筛选 |
| cmd | `create_todo_tag` | 事项和笔记 | 标签管理可创建未使用的标签 |
| cmd | `set_todo_tag_color` | 事项和笔记 | 预设色和自定义十六进制颜色 |
| cmd | `update_todo_tag` | 事项和笔记 | 管理弹窗修改名称与颜色，改名同步已有引用 |
| cmd | `delete_todo_tag` | 事项和笔记 | 删除标签并移除引用，保留记录 |
| cmd | `add_todo` | 事项和笔记 | 文字、排期、星标、父项和子事项 |
| cmd | `update_todo` | 事项和笔记 | 编辑正文与排期，可批量调整或清除日期 |
| cmd | `save_todo_with_images` | 事项和笔记 | 先保存记录，再在详情添加或移除图片，每条最多 8 张 |
| cmd | `read_todo_image` | 事项和笔记 | 详情从数据库读取图片，列表状态仅含图片标记和数量 |
| cmd | `set_todo_completed` | 事项和笔记 | 切换完成状态，未完成与已完成列表联动 |
| cmd | `move_todo` | 事项和笔记 | 支持同级排序、子树拖动、提升一级和按日改期 |
| cmd | `delete_todo` | 事项和笔记 | 删除记录时数据库触发器清理关联图片 |
| cmd | `list_notes` | 事项和笔记 | 笔记支持搜索、分组、标签筛选与手动排序 |
| cmd | `save_note` | 事项和笔记 | 新建和修改正文，详情单独管理图片 |
| cmd | `delete_note` | 事项和笔记 | 删除笔记时数据库触发器清理关联图片 |
| cmd | `list_computers` | 项目管理 | 本机档案管理，删除仅影响该档案的映射与配置 |
| cmd | `add_computer` | 项目管理 | 本机档案管理，删除仅影响该档案的映射与配置 |
| cmd | `rename_computer` | 项目管理 | 本机档案管理，删除仅影响该档案的映射与配置 |
| cmd | `delete_computer` | 项目管理 | 本机档案管理，删除仅影响该档案的映射与配置 |
| cmd | `list_launchers` | 项目管理 | 按电脑档案显示项目配置和应用页的自定义启动项，另有 Windows 已安装应用列表 |
| cmd | `save_launcher` | 项目管理 | 项目可指定编辑器。自定义启动项可命名并在系统选择器中指定本机文件或目录 |
| cmd | `delete_launcher` | 项目管理 | 移除项目或自定义应用入口只清理对应配置，保留磁盘文件 |
| cmd | `launch_entry` | 项目管理 | 自定义启动前显示完整目标路径，用户确认后由系统打开，脚本无法触发 |
| cmd | `launch_configured_project_editor` | 项目管理 | 项目入口、启动设置及编辑器，外部程序仅界面启动 |
| cmd | `open_workbench_project` | 项目管理 | 项目入口、启动设置及编辑器，外部程序仅界面启动 |
| cmd | `open_project_folder` | 项目管理 | 项目入口、启动设置及编辑器，外部程序仅界面启动 |
| cmd | `project_git_heads` | 项目管理 | 分支与逐文件状态、差异、获取和快进、暂存和提交确认 |
| cmd | `project_git_branches` | 项目管理 | 已接入本地与缓存远程分支列表、搜索和分页 |
| cmd | `switch_project_branch` | 项目管理 | 界面确认切换或创建跟踪分支 |
| cmd | `project_git_status` | 项目管理 | 分支与逐文件状态、差异、获取和快进、暂存和提交确认 |
| cmd | `project_git_update` | 项目管理 | 分支与逐文件状态、差异、获取和快进、暂存和提交确认 |
| cmd | `project_git_summary_input` | 项目管理 | 未接入 AI 生成提交说明，保留本地手动输入 |
| cmd | `project_git_commit` | 项目管理 | 分支与逐文件状态、差异、获取和快进、暂存和提交确认 |
| cmd | `open_project_repository` | 关于与更新 | 设置页打开固定 GitHub 仓库 |
| cmd | `open_latest_release` | 关于与更新 | 设置页打开固定 GitHub 发布列表 |
| cmd | `check_for_update` | 关于与更新 | 用户手动查询正式版元数据，仅认可原生架构匹配的安装包 |
| cmd | `download_update` | 关于与更新 | 手动下载原生安装包，校验大小和 SHA-256 后启动安装向导 |
| cmd | `install_update` | 关于与更新 | 正式实例从设置页启动已校验的原生安装向导，脚本不可触发 |
| cmd | `take_update_result` | 关于与更新 | 只查询内存中的检查状态，不启动安装 |
| cmd | `get_setting` | 窗口和设置 | 通过原生偏好表读取，自动化仅提供各模块公开状态 |
| cmd | `set_setting` | 窗口和设置 | 模块分别校验并保存，界面 JSON 只含可移植偏好 |
| cmd | `set_tray_recording` | 窗口和设置 | 主窗口录屏状态条，已启用托盘时显示红点和录制或暂停提示，待实机验收 |
| cmd | `restore_main_position` | 窗口和设置 | Windows 启动自动按显示器、工作区和 DPI 恢复，断屏回主屏 |
| cmd | `persist_main_position` | 窗口和设置 | Windows 普通主窗口移动、缩放后自动保存，临时实例禁用 |
| cmd | `tool_displays` | 显示器 | 截图和录屏可选择显示器，多屏待实机验收 |
| cmd | `turn_off_display` | 显示器 | 用户确认后发送 Windows 关闭显示器请求，未实机执行 |
| cmd | `disk_cleanup_drives` | 磁盘管理 | 固定磁盘总容量、剩余空间、回收站占用 |
| cmd | `disk_cleanup_scan` | 磁盘管理 | 后台扫描清理白名单或大文件，按类别、分页和逐项勾选 |
| cmd | `disk_cleanup_cancel` | 磁盘管理 | 取消、切换磁盘及离开工具页清除未提交计划 |
| cmd | `disk_cleanup_remove` | 磁盘管理 | 仅用户确认后重新核验并送系统回收站，待实机验收 |
| cmd | `disk_cleanup_open_system` | 磁盘管理 | 用户点击后打开回收站或 Windows 存储设置 |
| cmd | `screen_pick_color` | 取色 | Win32 交互取色、HEX 复制与历史色块，待实机验收 |
| cmd | `copy_color` | 取色 | Win32 交互取色、HEX 复制与历史色块，待实机验收 |
| cmd | `native_capture_available` | 截图 | 原生截图编辑、显示器与目录设置、状态和结束操作，待实机验收 |
| cmd | `start_native_capture` | 截图 | 原生截图编辑、显示器与目录设置、状态和结束操作，待实机验收 |
| cmd | `configure_native_capture` | 截图 | 原生截图编辑、显示器与目录设置、状态和结束操作，待实机验收 |
| cmd | `native_capture_status` | 截图 | 原生截图编辑、显示器与目录设置、状态和结束操作，待实机验收 |
| cmd | `native_capture_runtime` | 截图 | 原生截图编辑、显示器与目录设置、状态和结束操作，待实机验收 |
| cmd | `sync_native_capture_shortcuts` | 截图 | 正式实例启动读取快捷键设置，注册效果待实机验收 |
| cmd | `register_native_capture_shortcut` | 截图 | 在设置中启用截图和录屏两组全局热键，冲突待实机验收 |
| cmd | `unregister_native_capture_shortcut` | 截图 | 关闭开关或退出时注销，待实机验收 |
| cmd | `edit_native_capture_shortcut` | 截图 | 支持 Ctrl、Alt、Shift 与字母数字组合，冲突时回滚 |
| cmd | `control_native_capture` | 截图 | 原生截图编辑、显示器与目录设置、状态和结束操作，待实机验收 |
| cmd | `native_capture_ocr_result` | 截图 | Windows 本机 OCR，自动翻译默认关闭，按模型和接口地址授权本次运行 |
| cmd | `native_capture_pending_ocr` | 截图 | 后台识别后直接通知原生编辑器，无网页轮询接口 |
| cmd | `start_screen_recording` | 录屏 | 录屏目录、倒计时、光标、帧率和跨页暂停/结束，计时模拟测试，待实机验收 |
| cmd | `stop_screen_recording` | 录屏 | 录屏目录、倒计时、光标、帧率和跨页暂停/结束，计时模拟测试，待实机验收 |
| cmd | `screen_recording_status` | 录屏 | 录屏目录、倒计时、光标、帧率和跨页暂停/结束，计时模拟测试，待实机验收 |
| cmd | `begin_tool_export` | 工具导出 | 画板和截图分别发起保存，未保留旧版通用导出协议 |
| cmd | `append_tool_export` | 工具导出 | 原生模块直接写文件，未开放分块追加接口 |
| cmd | `finish_tool_export` | 工具导出 | 画板导出 PNG，截图和录屏由各自模块完成保存 |
| cmd | `reveal_tool_output` | 工具导出 | 录屏和草稿可打开目录，未统一提供定位导出文件的入口 |
| cmd | `pause_screen_recording` | 录屏 | 录屏目录、倒计时、光标、帧率和跨页暂停/结束，计时模拟测试，待实机验收 |
| cmd | `new_capture_draft` | 截图草稿和贴图 | 截图使用临时目录，复制和贴图可选留存，MP4 录屏结果库可播放、另存与确认删除 |
| cmd | `read_capture_draft` | 截图草稿和贴图 | 可选合成 PNG 留存、列表、另存和确认删除，可选保留复制原图与标注并重新编辑 |
| cmd | `save_capture_draft` | 截图草稿和贴图 | 可选合成 PNG 留存、列表、另存和确认删除，可选保留复制原图与标注并重新编辑 |
| cmd | `delete_capture_draft` | 截图草稿和贴图 | 可选合成 PNG 留存、列表、另存和确认删除，可选保留复制原图与标注并重新编辑 |
| cmd | `list_capture_drafts` | 截图草稿和贴图 | 可选合成 PNG 留存、列表、另存和确认删除，可选保留复制原图与标注并重新编辑 |
| cmd | `open_system_capture_editor` | 截图草稿和贴图 | 直接启动原生框选和标注编辑器，不恢复旧版分层草稿 |
| cmd | `capture_window_ready` | 截图草稿和贴图 | 原生窗口内部记录就绪信号，未暴露独立网页回调 |
| cmd | `close_system_capture_editor` | 截图草稿和贴图 | 可通过 Esc 或主窗口结束捕获，待实机验收 |
| cmd | `pin_capture` | 截图草稿和贴图 | 截图或草稿贴图，支持复制、关闭，待实机验收 |
| cmd | `close_pinned_capture` | 截图草稿和贴图 | 截图或草稿贴图，支持复制、关闭，待实机验收 |
| cmd | `quit_app` | 窗口和系统 | 支持托盘退出及最后窗口关闭后退出，真实托盘行为待验收 |
