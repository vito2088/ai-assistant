# 原生版项目结构

下表记录当前实现。后续开发遵循 [GPUI 与 Wry 混合架构](hybrid.md)，新页面在同一窗口内完成操作。

在 `native/` 下开发。旧版 Tauri 是独立入口，两边的运行目录和 SQLite 文件分开。原生程序在编译时复用图标、海湾插画、编辑器与 Markdown 组件。

| 目录或文件 | 职责 |
| --- | --- |
| [core/src](../core/src/lib.rs) | 独立于 GPUI 的 SQLite、校验和文字导入。多模块扩展时按业务拆成文件 |
| [core/src/legacy.rs](../core/src/legacy.rs) | 手动确认后由后台线程只读打开固定旧库，重映射事项和标签，验证图片，以同一事务追加记录及一次性标记。原计划毫秒时间存于 legacy_schedule，修改计划日时由触发器清除 |
| [core/src/planner.rs](../core/src/planner.rs) | SQLite 启动迁移、日期格式校验、修改事项及排期 |
| [src/workspace/planner.rs](../src/workspace/planner.rs) | 周视图、日期选择器、日程和星标筛选。脚本与界面共用 visible 查询 |
| [protocol/src](../protocol/src/lib.rs) | 可单独依赖的 Rust 命令类型和 JSON Schema。脚本和 AI 工具从这里发现能力 |
| [src/services](../src/services/) | 终端进程、SFTP、文档读写与本机文件操作 |
| [src/workspace/terminal](../src/workspace/terminal/) | 原生终端、鼠标、远程文件、AI 建议 |
| [src/capture](../src/capture/) | 适配 Win32 截图与录屏模块，处理临时文件、贴图、Windows OCR 和手动翻译 |
| [src/workspace/files](../src/workspace/files/) | 编辑器目录树、磁盘扫描和批量操作 |
| [src/workspace/files.rs](../src/workspace/files.rs) | 目录浏览、编辑器标签和只读预览。每个标签保留自己的 WebView 与通信实例，按 ID 分发保存响应和超时，只有当前标签可见 |
| [src/webview](../src/webview/) 和 [web-bridge](../packages/web-bridge/) | 内嵌资源、消息来源及文档授权、请求响应和事件 |
| [src/main.rs](../src/main.rs) | 进程入口、窗口、配置和可选控制通道 |
| [src/workspace.rs](../src/workspace.rs) | 页面路由、公共布局、事项与笔记视图 |
| [src/workspace/writing.rs](../src/workspace/writing.rs) | 事项和笔记共用 Markdown 工具栏与 GPUI TextView。列表和全文预览禁用外部图片，预览时保留编辑器状态，不创建 WebView2 子窗口。事项行的日历按钮可通过 `plan_todo` 改到今天、明天、下周一或清除日期。笔记可用 `prepare_todo_from_note` 生成待确认的事项草稿。新事项按正文起始日期自动填写计划日，保留原文，手动选择或清除日期及日程页的日期优先。列表工具栏可撤销最后一次勾选或恢复。事项用 Enter 保存、Shift+Enter 换行。笔记编辑区用 Ctrl+Enter 保存，Ctrl+F 聚焦当前列表搜索，macOS 使用 Command。宽屏笔记左侧显示列表，右侧显示编辑器，格式工具和预览位于编辑器顶部。窄屏、批量整理和详情模式使用上下布局，格式工具位于输入区下方。事项的次要操作在悬停行时显示，标签筛选行仅在有标签、分组或子事项等内容时显示。 |
| [src/workspace/navigation.rs](../src/workspace/navigation.rs) | 自绘标题栏、主导航、二级页签、侧栏偏好、脚本可见的导航清单 |
| [src/workspace/projects.rs](../src/workspace/projects.rs) 和 [core/src/projects.rs](../core/src/projects.rs) | 本机项目快捷入口、收藏、文件夹选择与本地保存。后台调用 [branch.rs](../core/src/branch.rs) 查询当前分支，按项目 ID 暂存结果，移出列表时清除 |
| [AI 页](../src/workspace/assistant.rs) 与 [模型设置](../src/workspace/models.rs) | [共享模型与会话接口](assistant-pet.md)，实际请求由后台线程处理，密钥只在本机解密 |
| [备份](../core/src/backup.rs) | SQLite 快照与下次启动恢复，确认只在设置界面进行 |
| [应用首页](../src/workspace/tools/launcher.rs) 和 [捕获设置](../src/workspace/capture/setup.rs) | 内置和系统应用共用搜索与分栏。截图、录屏卡片先进入各自的设置页，开始操作仅在本地触发。快捷键沿用直接捕获。仅在本次捕获隐藏了主窗口时恢复显示 |
| [src/workspace/tools.rs](../src/workspace/tools.rs) 和 [core/src/calculator.rs](../core/src/calculator.rs) | 应用入口、按键、历史记录与本地算式求值 |
| [src/workspace/commands.rs](../src/workspace/commands.rs) | 公共命令分发，处理状态和文档操作 |
| [core/src/collaboration.rs](../core/src/collaboration.rs) | 原生会话、独立草稿、任务状态和按任务 ID 与阶段校验的结果写入 |
| [src/workspace/collaboration.rs](../src/workspace/collaboration.rs) 和 [collaboration/](../src/workspace/collaboration/) | 异步起草、复核、会话选择、任务视图和控制协议 |
| [core/src/collaboration/members.rs](../core/src/collaboration/members.rs) | 成员配置、会话分工和逐轮记录。原生旧库通过新增关联表兼容 |
| [members.rs](../src/workspace/collaboration/members.rs) 与 [execution.rs](../src/workspace/collaboration/execution.rs) | 成员表单与选择、按角色发送模型请求、异步交接、按原任务上下文重试 |
| [src/workspace/provider.rs](../src/workspace/provider.rs) | 协作和页面 AI 共用的模型地址校验、请求与响应解析 |
| [src/workspace/browser.rs](../src/workspace/browser.rs) | WebView2 生命周期、异步事件、标签和快照版本 |
| [src/workspace/browser/](../src/workspace/browser/) | UI、浏览器命令、页面读取、模型建议与测试 |
| [src/automation/](../src/automation/) | 标准输入输出适配和平台截屏，隔离阻塞 I/O |
| [scripts/](../scripts/) 和 [tests/](../tests/) | 可复用客户端、真实窗口和网页集成测试 |

## 新增功能的顺序

1. 先定义状态、查询、操作、错误和确认边界。业务逻辑进入 `core/src/<feature>.rs`，不要让数据层持有窗口句柄。只涉及临时界面的状态留在对应页面。
2. 在 `assistant-protocol` 中增加命令，大模块使用独立的动作枚举。补充字段说明、范围与测试。以稳定名称和记录 ID 定位目标。通过 `describe` 验证新命令出现在运行时 Schema 中。
3. 在 `src/workspace/<feature>/commands.rs` 实现分发，页面和脚本调用相同业务方法。UI、业务操作、平台适配、模型建议分别放置。避免把验证仅放在按钮事件里。
4. 对耗时操作使用后台任务，结果带上关联的记录、标签或版本号。数据变更及时更新视图。需要确认的动作只建立待确认状态，由用户在可见窗口完成。
5. 新增单元测试、GPUI 交互测试和一条脚本路径，覆盖无效参数、过期结果和取消。更新本目录文档和 [控制协议](automation.md)，用临时实例验证，不在用户库里生成测试数据。

## 窗口和数据兼容性

Windows 版在 [position.rs](../src/position.rs) 中单独管理主窗口位置。普通实例将显示器设备名、工作区相对偏移和尺寸按逻辑像素写入应用数据目录的 `window-position.json`，移动或缩放后等待 350 毫秒合并写入，关闭前补写。最大化、最小化、全屏、隐藏和置顶状态不覆盖普通窗口记录。`--temporary` 跳过读取与保存。启动时按当前显示器 DPI 换算物理坐标，限制在任务栏外的可用工作区内。原显示器已移除时在主显示器居中。文件损坏或不可用时沿用默认布局。

纯逻辑测试 `position::tests` 覆盖负坐标、副屏移位、缩放改变、断屏与越界。手动验证可将普通窗口拖到不同缩放的副屏并关闭，重新打开后检查标题栏和大小，再断开副屏重启检查主屏位置。临时实例拖动后关闭，确认日常实例的位置记录保持不变。

Windows 主窗口使用 GPUI Kit 的 TitleBar 和配套窗口选项绘制标题、当前页面与临时标记。窗口按钮和拖动区域使用平台命中测试。品牌区的侧栏开关与拖动区域分开。主侧栏分为工作区、快捷应用和已打开，「事项与笔记」共用一个侧栏入口。内容区按设置顺序切换两类记录，事项保留最近访问的筛选页和所选日程日期，笔记在顶部显示搜索框。底部的桌宠和设置共用一行图标，悬停可查看名称。新页面在 navigation.rs 的 groups() 登记。[已打开列表](../src/workspace/navigation/opened.rs)按类型汇总各模块的标签与会话，展开侧栏时在栏内展开一组。折叠时图标角标显示数量，悬停或单击后在右侧弹出列表，移出或选择后关闭。浏览器按菜单范围裁剪原生网页。WebView2 子窗口的物理边界由下方内容区重新计算。

原生版启动时在事务中检查 todos 的字段，仅补充缺失的 due、starred 和 parent_id 列。已有事项默认没有计划日和星标。日期按本地日历存储，与毫秒时间戳分开。旧版 Tauri 的源库不参与迁移。

## 当前验证范围

Windows x64 是首个验证目标。窗口由 GPUI 绘制，网页是 Wry 承载的 WebView2 子窗口，GPUI 布局计算其物理像素边界。浏览器 UI 与业务命令不依赖 Chromium 调试端口。集成测试使用本机回环网页和模拟模型。正式模型、其他操作系统和发布安装包需要分别验证。

## 共享模块与状态

- [appearance.rs](../src/workspace/appearance.rs) 管理 GPUI 颜色和语言。构建时合并已有词典与 [原生界面补充词条](../web/labels.txt)。内置面板通过独立通信包接收 appearance 事件，外部网页不接收。
- [cli.rs](../src/services/cli.rs) 负责本机文本执行器，向固定程序的标准输入写入消息，限制超时与输出长度。协作模块负责按成员历史权限分配上下文和取消。
- [transfer.rs](../src/services/transfer.rs) 负责批量复制的临时目录、无覆盖提交和逆序回滚。回收站委托 Windows Shell。远程 SFTP 与本机文件操作相互独立。
- 项目路径按电脑档案映射，编辑器保留已打开文档的实际路径。切换档案只影响此后从项目列表打开的入口。

文件管理的收藏和重命名共用 [名称编辑页](../src/workspace/files/names.rs)。收藏在 SQLite 偏好中保存，兼容原生版早期路径列表。磁盘重命名使用[同目录暂存与逆序回滚](../src/services/transfer/rename.rs)，失败时保留未恢复的暂存项。

文件管理的[标签栏](../src/workspace/files/tabs.rs)按实例保存各标签的目录、导航历史、搜索和排序。重新选中标签时重新读取目录，不缓存整个文件列表。[工具栏和路径导航](../src/workspace/files/chrome.rs)沿用旧版 shared/icons.ts 图形。文件夹和项目标签可从左侧「已打开」切换。文件页默认收起「快速访问」，展开后可查看文件夹标签和常用位置。

[系统状态栏](../src/workspace/metrics.rs)由单独的 GPUI 实体渲染，后台采样 CPU、内存和网速，系统盘使用率每 30 秒刷新。关闭显示后暂停采样。可见性存入本机偏好。

文件管理的[右键菜单和文件剪贴板](../src/workspace/files/clipboard.rs)由主窗口持有。粘贴时通过[文件传输服务](../src/services/transfer.rs)重新读取目标目录并进行冲突检查，使用已有的暂存、提交和逆序回滚流程。

[ZIP 服务](../src/services/transfer/archive.rs)在后台按选中项逐个处理，通过同目录暂存和不覆盖提交保护目标。解压时逐段校验路径并拒绝链接。[窗口预览](../src/workspace/files/archive.rs)负责确认、停止、完成数量和字节进度。压缩前遍历普通文件，解压前统计 ZIP 声明的解压大小。每块写入后累计进度，约每 80 毫秒推送一次中间值，并在每项完成时发送最新结果。文件列表使用嵌套 GPUI 菜单，行菜单优先于背景菜单。

## 桌面交互

功能迁移时先核对旧版或系统原生操作的入口、焦点、键盘操作和取消后的返回位置。短时确认、选择和改名应在当前目录上方打开紧凑的圆角对话框。背景保留原标签、目录和滚动位置，确认与取消集中在右下角。多条内容在对话框内滚动，少量内容按实际高度显示。用临时实例截图和键盘测试检查这些交互。

[文件对话框](../src/workspace/files/dialog.rs)统一管理新建、移入回收站、还原、粘贴、ZIP、改名和收藏。新建在当前目录做单个名称校验，后台以独占创建方式提交，成功后刷新并定位到新条目。代码编辑器的新建仍使用系统保存对话框。使用 GPUI 在窗口内绘制，遮罩阻止点击背景。粘贴预览可通过 Esc、关闭按钮或取消返回文件列表，保留剪贴板。执行中的操作使用停止按钮。

### Windows 回收站

[Shell 适配器](../src/services/recycle_bin.rs) 在独立 STA 线程枚举项目，按删除时间倒序排列。还原时重新枚举，根据项目物理标识找到对应的 Shell 对象，不按显示名或原路径猜测。清空调用 SHEmptyRecycleBinW 并保留系统确认和进度窗口，范围覆盖所有驱动器。

[文件管理视图](../src/workspace/files/bin.rs) 保留当前文件夹标签，离开回收站后丢弃异步返回的旧列表。搜索期间隐藏清空入口。单项还原复用文件操作弹窗。自动化测试使用模拟条目，真实写操作仅在隔离的 Windows 环境中手动验收。

### Office 预览和基础编辑

[分隔文本服务](../src/services/grid.rs) 保留 CSV 和 TSV 的编码、分隔符、未修改字段及换行。无 BOM 且可解码为 UTF-8 时优先 UTF-8。[BIFF8 服务](../src/services/grid_xls.rs) 更新 XLS 的 Workbook 流，保留其他复合文档流，公式只读。保存前逐表核对单元格、公式与合并范围。三种格式仅编辑内容，文件和编辑数据各限 8 MiB。

[基础文档服务](../src/services/basic_office.rs) 生成 DOCX 段落和 XLSX 单工作表文本单元格。DOCX 仅允许可逐字节重建的文件直接保存。XLSX 通过 [工作簿服务](../src/services/xlsx.rs) 按关系定位可见工作表，用稀疏坐标传递单元格，逐项修改 XML 后回读验证。[样式服务](../src/services/xlsx_styles.rs) 克隆选区原有字体、填充及单元格样式，追加变更后的样式并复用相同组合。原包和编辑数据各限 8 MiB，首次保存保留 .bak。其他文档可通过系统默认应用编辑，或从完整预览生成基础副本，原文件不变。新建使用同目录临时文件并禁止覆盖。编辑器沿用 Document 的原文件比对、草稿和原子替换。正文最多 512 KiB、20000 行，新建文本副本最多 300 行 × 60 列，每格 4096 字节。表格使用制表符和换行与编辑器同步，公式按普通字符串保存。

[读取服务](../src/services/office.rs) 在后台线程中读取工作簿和文档，不执行宏或计算公式。工作簿使用缓存值，文件上限 32 MiB，ZIP 解压声明总量上限 128 MiB。CSV 和 TSV 按 UTF-8 读取前 2 MiB。最多预览 300 行、60 列，每个单元格最多 4096 字节。DOCX 和 ODT 仅提取正文，文件上限 64 MiB，正文 XML 上限 8 MiB，文本上限 512 KiB。

[原生视图](../src/workspace/files/office.rs) 每页渲染 30 行。关闭或切换文件时丢弃过期结果。脚本测试见 [office.py](../tests/office.py)。

### PDF 渲染

[PDF 服务](../src/services/pdf.rs) 使用 Windows.Data.Pdf。每次打开在独立的 WinRT 工作线程读取一次文件并复用文档，页面按需渲染为 PNG。输入限制为 64 MiB，输出按最长边 8192 像素和 1600 万像素预算缩放。退出预览时释放请求通道，后台线程完成当前请求后退出。

### 同名冲突和合并

[合并服务](../src/services/transfer/merge.rs) 在后台枚举重叠子树，保留目标独有文件。仅普通文件之间支持替换。预览记录路径、类型、大小、创建时间和修改时间。提交前重新检查，复制时先在目标目录暂存，再使用无覆盖移动逐项发布。替换前将旧文件移入同一暂存目录，失败时逆序回滚，回滚不完整时保留暂存目录并报告路径。成功剪切后仅尝试移除空来源目录。此机制不保证断电恢复。测试见 [merge.py](../tests/merge.py)。

### 本地音视频

[媒体宿主](../src/webview/media.rs) 使用独立的临时 Wry 视图。[页面](../web/pages/media/main.ts) 通过 web-bridge 包接收播放控制并上报播放状态和关闭请求。宿主只向此视图提供页面和当前文件的内存快照，支持单段 HTTP Range。文件读取沿用 64 MiB 上限，在后台进行。页面无本地路径参数和外部网络权限，关闭后销毁会话。

### 文件列表与系统选择器

[选择逻辑](../src/workspace/files/selection.rs) 按显示顺序计算范围，按路径保存选中项。鼠标框选使用当前滚动区域的行边界。更新搜索、排序、翻页后，批处理选择与新页面取交集。已暂存的复制或剪切来源独立保存，切换目录不清空剪贴板。

[路径校验](../src/services/transfer/picker.rs) 在后台检查系统选择器返回的绝对路径、类型、重复项和保存目录。保存前拒绝已有同名项目，提交时仍使用独占创建或无覆盖移动，避免检查后文件变化导致覆盖。脚本不接收任意系统选择器路径。

### 编辑器工作区

目录树由 `src/workspace/files/tree.rs` 管理。后台只重新读取已展开的目录，各根目录独立保存展开层级。刷新、移出目录或切换工作区会使旧的异步读取结果失效。目录树与 Wry 文档标签独立，移出目录不关闭文档。文件选择器用于添加本机目录，脚本只接受已登记项目 ID。状态查询只公开根目录的临时 ID 和展开状态。

### Git 分支

`src/workspace/branch_picker.rs` 管理分支弹窗、过滤、键盘选择和分页。`core/src/branch.rs` 在后台查询项目自身的 Git 引用。脚本能打开、查询、筛选、翻页、预选和关闭弹窗。实际切换由界面发起，在执行前复核当前分支与目标引用，不使用强制切换。切换电脑档案、修改映射和移出项目会清除未执行的选择。

### 工作区与终端联动

文件列表通过 `add_folder_to_editor` 或 `add_selected_folders_to_editor` 复用工作区追加流程。CMD 直接输入通过 `terminal/completion.rs` 从提示符解析当前目录，在后台按本机 Git 引用构建候选。结果回写前检查会话、输入序号和完整提示行，过滤 CMD 操作符。项目分支弹窗单独请求工作区状态，终端补全不扫描文件变更。远程更新只由界面触发，使用 Git fetch，不执行合并、提交或推送。

### Windows 单实例与托盘

普通启动在打开数据库前创建会话内的命名事件。再次启动会唤回主窗口。临时预览和标准输入输出控制实例独立运行。默认点击关闭按钮隐藏到系统托盘，最小化按钮仍保留任务栏窗口。左键托盘图标恢复窗口，右键选择“退出”会检查文件操作、录屏和未保存编辑。设置中可关闭托盘驻留。
