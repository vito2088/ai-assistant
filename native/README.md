# 桌面小助手 · 原生预览

本目录是独立的 Rust 工作区。桌面界面使用 GPUI 和 GPUI Kit，不带悬浮球。浏览器在打开网页时创建 Windows WebView2 子窗口。关闭最后一个主窗口会退出应用。

[浏览器与页面 AI](docs/browser.md) · [脚本、AI 工具与窗口截图](docs/automation.md) · [项目结构和功能开发流程](docs/architecture.md)

## Windows 启动

在仓库根目录双击 [start-native.cmd](../start-native.cmd)。脚本使用 Rustup、MSVC 和 Windows SDK，首次运行会构建依赖。工具链由本目录的 `rust-toolchain.toml` 指定。默认编译缓存位于 `%LOCALAPPDATA%\my-assistant-native\target`，也可通过 `CARGO_TARGET_DIR` 指定。

在 PowerShell 中运行以下命令可临时试用。临时模式只用内存数据库，退出后清空。

```powershell
.\start-native.cmd --temporary
```

[功能对照和旧版构建](docs/parity.md) 记录各栏目的迁移进度，以及未迁移功能的入口。

## 目前能做什么

- 顶部使用应用自绘标题栏。通过左侧栏上方的按钮切换完整导航与图标导航，普通模式会记住选择。
- 「日程」从今天开始，左右箭头切换周，圆点标记当天有未完成的事项。选中一天后，在上方输入框添加事项即可排到该日。点铅笔修改日期，点日期旁的叉清空日期后保存。
- 星标可把重要事项排在同一完成状态的其他事项之前。「星标事项」里新建的事项自动加星。超过本地计划日仍未完成的事项出现在「已逾期」。这些日期只用来安排日程，不触发定时通知。
- 主导航沿用旧版的九个栏目，底部是「设置」。二级页签放在内容区上方，点击侧栏返回「事项与笔记」或「项目管理」时会恢复本次会话里上次打开的子页。
- 「项目管理」支持按名称或路径搜索、添加本机文件夹、收藏、用系统文件管理器打开目录和移出列表。只保存快捷入口，移出列表不会删除文件。原生版尚未迁移旧版的 Git 和多电脑管理能力。
- 「应用」可搜索内置工具和系统应用入口。「计算器」支持四则运算、小数、百分比、括号、正负切换、退格、回车计算和最近 8 次成功结果，可点击历史结果复用。
- 「AI 协作」可以按项目整理会话，在多个会话之间切换、保留草稿、筛选进行中的任务。在「AI 成员」中分别指定起草和复核角色、模型与说明。点击「任务总览」筛选状态或查找成员，打开失败的任务可以重试。复核失败时可沿用起草结果。[模型配置和操作说明](docs/collaboration.md)
- 「Codex」「终端」「文件管理」「代码编辑器」及部分工具通过旧版窗口打开。其他栏目可从标题栏进入对应旧版功能。原生临时模式只隔离原生数据，旧版仍使用正常数据。
- 在「全部事项」「待完成」「已完成」之间切换，输入文字后按 Enter 新增事项，点击复选框切换状态。每条最多 200 个字符。
- 在「笔记」中输入多行文字并保存，每篇最多 2000 个字符。
- 搜索当前列表，编辑已有记录，删除前二次确认。
- 浏览器支持多标签、书签、设置主页和搜索引擎。点击「页面 AI」可以本地读取页面，配置模型后再提问或提出操作。
- 脚本可以启动自己控制的实例、列出命令、操作记录和标签、读取网页或截取应用窗口。普通启动默认关闭控制通道。
- 普通模式下，保存的记录位于 `%APPDATA%\com.myassistant.native\assistant.db`。AI 会话自动保存草稿，未提交的事项和笔记不会在退出后保留。

### 导入旧版文字

在「设置 → 本地数据」中点击「导入一次」才会读取旧版数据库。程序以只读方式打开 `%APPDATA%\com.myassistant.desktop\assistant.db`，把事项和笔记文字追加到原生版。已有记录不会被覆盖。导入失败时整批回滚，可以重试。

完成状态、创建时间与笔记修改时间会保留。子事项平铺显示，纯图片事项跳过。标签、附件、计划时间、设置、终端和 AI 资料均不导入。每个原生数据库只允许成功导入一次，两个版本的后续编辑互相独立。

## 开发与测试

从仓库根目录执行。界面在编译时引用仓库里的应用图标与海湾插画，无需 npm 或 Vite。

```powershell
Set-Location native
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\my-assistant-native\target"
cargo build --locked
cargo test --workspace --locked
python scripts/assistant.py
python tests/planner.py
python tests/tools.py
python tests/collaboration.py
python tests/webview.py
cargo run --locked
```

Python 脚本只需要 Python 3 标准库，使用临时实例。网页测试需要 Windows 图形桌面、WebView2 Runtime 和可用的本地端口 18827。测试会留下窗口 PNG。完整 AI 协作、终端、文件管理、桌面截图录屏、提醒、系统托盘和全局快捷键仍由原有 Tauri 应用提供。运行旧版请使用仓库根目录下的 `start-dev.cmd`。
