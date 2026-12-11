# 项目结构与模块设计

## 目录边界

| 职责 | 前端 | Rust |
| --- | --- | --- |
| 应用入口、窗口模式、菜单和 IPC 注册 | `src/app` | `src-tauri/src/lib.rs` |
| 待办和速记 | `src/features/documents` | `src-tauri/src/documents` |
| 截图、录屏、贴图与 OCR 接入 | `src/features/capture` | `src-tauri/src/capture` |
| 绘画、取色、计算器和灭屏 | `src/features/tools` | `src-tauri/src/tools` |
| 提醒与计时 | `src/features/reminders` | `src-tauri/src/reminders` |
| AI 聊天与协作 | `src/features/ai` | `src-tauri/src/ai` |
| 本地终端与 SSH | `src/features/terminal` | `src-tauri/src/terminal` |
| [文件管理](files-browser-design.md) | `src/features/file-manager` | `src-tauri/src/file_manager` |
| [浏览器](files-browser-design.md) | `src/features/browser` | `src-tauri/src/browser` |
| [代码编辑器](code-editor-design.md) | `src/features/code-editor` | `src-tauri/src/code_editor` |
| 设置、版本查询与系统集成 | `src/features/settings` | `src-tauri/src/platform` |
| 通用弹窗和国际化 | `src/shared` | — |

```mermaid
flowchart LR
    Shell[应用入口与窗口] --> Frontend[前端功能模块]
    Frontend --> Shared[通用界面与国际化]
    Frontend -->|Tauri IPC| Native[对应的 Rust 模块]
    Native --> Data[(SQLite 与本机设置)]
    Native --> System[系统接口]
    Native -->|手动检查新版| GitHub[GitHub Releases API]
```

## 实施顺序

1. 按职责移动源码并更新导入、构建入口、原生图标生成脚本和测试路径。保持现有 IPC 命令名称、数据目录和 SQLite 表结构。
2. 从主入口拆出待办视图、时间轴和编辑弹窗。把待办与速记的 Rust 命令移入文档模块。主窗口负责导航、全局刷新和窗口模式。
3. 给「设置 → 关于」增加手动版本检查。Rust 读取 GitHub 的最新正式发布，按语义版本比较并返回结果。用户可打开项目发布页下载。
4. 运行前端测试、生产构建和 Rust 检查，更新文档索引后同步源码远程。

## 新功能放置规则

- 功能视图、状态和业务样式放入所属模块。共享弹窗和翻译通过 `src/shared` 引用。新的领域状态优先由功能模块管理。
- Rust 命令在对应业务模块实现，在应用入口集中登记。模块读取数据库和窗口句柄时使用既有入口。
- 数据格式或 IPC 发生变化时，先确定旧安装数据如何读取，再按需更新回归测试、用户文档和发布说明。
