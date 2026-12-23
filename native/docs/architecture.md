# 原生版项目结构

在 `native/` 下开发。旧版 Tauri 是独立入口，两边的运行目录和 SQLite 文件分开。原生程序只在编译时引用旧项目中的图标和海湾插画。

| 目录或文件 | 职责 |
| --- | --- |
| [core/src](../core/src/lib.rs) | 独立于 GPUI 的 SQLite、校验和文字导入。多模块扩展时按业务拆成文件 |
| [core/src/planner.rs](../core/src/planner.rs) | SQLite 启动迁移、日期格式校验、修改事项及排期 |
| [src/workspace/planner.rs](../src/workspace/planner.rs) | 周视图、日期选择器、日程和星标筛选。脚本与界面共用 visible 查询 |
| [protocol/src](../protocol/src/lib.rs) | 可单独依赖的 Rust 命令类型和 JSON Schema。脚本和 AI 工具从这里发现能力 |
| [src/main.rs](../src/main.rs) | 进程入口、窗口、配置和可选控制通道 |
| [src/workspace.rs](../src/workspace.rs) | 页面路由、公共布局、事项与笔记视图 |
| [src/workspace/navigation.rs](../src/workspace/navigation.rs) | 自绘标题栏、主导航、二级页签、旧版入口、脚本可见的导航清单 |
| [src/workspace/projects.rs](../src/workspace/projects.rs) 和 [core/src/projects.rs](../core/src/projects.rs) | 本机项目快捷入口、收藏、文件夹选择与本地保存 |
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

Windows 主窗口使用 GPUI Kit 的 TitleBar 和配套窗口选项绘制标题、当前页面与临时标记。窗口按钮和拖动区域使用平台命中测试。品牌区的侧栏开关与拖动区域分开。主导航沿用旧版顺序和图标，二级页签来自 navigation.rs 的 groups()，新页面需要在其中登记，未迁移的栏目用 legacy 字段标识。WebView2 子窗口的物理边界由下方内容区重新计算。

原生版启动时在事务中检查 todos 的字段，仅补充缺失的 due 和 starred 列。已有事项默认没有计划日和星标。日期按本地日历存储，与毫秒时间戳分开。旧版 Tauri 的源库不参与迁移。

## 当前验证范围

Windows x64 是首个验证目标。窗口由 GPUI 绘制，网页是 Wry 承载的 WebView2 子窗口，GPUI 布局计算其物理像素边界。浏览器 UI 与业务命令不依赖 Chromium 调试端口。集成测试使用本机回环网页和模拟模型。正式模型、其他操作系统和发布安装包需要分别验证。
