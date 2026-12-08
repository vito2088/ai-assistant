# 磁盘管理与清理

2026-12-08 · Windows

用户可以查看 Windows 各盘容量，了解选中盘有哪些文件可清理，再确认释放空间。入口是「工具 → 磁盘管理」。

## 页面流程

1. 打开面板后，顶部列出本地固定磁盘的总容量和可用空间，默认选中系统所在盘。
2. 点击「扫描可清理文件」。扫描期间支持取消和切换磁盘。结果按类别显示文件数、估算可清理量和文件明细。
3. 用户可按类别、分页或逐个勾选。底部显示已选文件数、估算释放空间和「清理所选」按钮。未勾选任何项目时按钮禁用。
4. 二次确认弹窗列出类别、文件数和估算空间，并说明所选文件会永久删除。
5. 完成后重新读取磁盘可用空间，并显示成功删除、跳过、失败的文件数。结果可展开查看跳过及失败原因。

## 清理范围

| 类别 | 页面行为 |
| --- | --- |
| 用户临时文件 | 当前用户 `Temp` 中至少 24 小时未修改的 `.tmp` 和 `.temp` 文件。 |
| Chrome 和 Edge 缓存 | 默认用户数据目录下，`Default` 和 `Profile N` 内的 `Cache`、`Code Cache`、`GPUCache`。进程仍在运行或状态无法确认时跳过对应浏览器。 |
| DirectX 着色器缓存 | 当前用户 `D3DSCache` 中至少 24 小时未修改的文件。 |
| 回收站 | 显示选中盘的占用，并提供「打开回收站」，由用户在 Windows 中查看和处理。 |
| 系统清理 | 提供「打开 Windows 存储设置」，由系统处理 Windows 更新残留、旧系统文件等。 |

待办、速记、设置、草稿、用户文档和浏览器的账号、历史记录、下载及离线站点数据属于受保护数据。扫描范围由 Windows 当前用户的本地应用数据目录及上表目录确定，且只取选中盘。每类最多列出体积最大的 5,000 个文件，所有项目初始未勾选。

## 模块与验收

### Codex 和 Claude Code 清理设计

工具页沿用扫描、按类别勾选、预览和二次确认。应用缓存与诊断日志分别显示，诊断日志至少保留最近 7 天，缓存至少保留最近 24 小时。

| 类别 | Windows 清理白名单 |
| --- | --- |
| Codex 缓存 | Codex Desktop 的默认 Roaming 目录或 Windows 商店包的 LocalCache，仅限 Chromium 的 `Cache`、`Code Cache`、`GPUCache`、`DawnGraphiteCache` 和 `DawnWebGPUCache`。 |
| Codex 诊断日志 | 默认用户目录下 `.codex/log/codex-tui.log`。 |
| Claude Code 缓存 | 默认用户目录下 `.claude/cache/changelog.md`，属于可重新获取的发行说明。 |
| Claude Code 诊断日志 | 默认用户目录下 `.claude/debug/` 直接子文件中的 UUID 命名 `.txt` 及对应的 `.1.txt` 轮转副本。 |

每个候选文件绑定到发现它的标准 Windows 目录及选中磁盘。按文件标识合并重复候选，覆盖 Windows 商店应用目录映射。候选白名单不读取项目目录、会话文件、SQLite 状态库、凭据、配置、记忆、技能、插件、快照、附件和待办数据。自定义数据目录与 WSL 数据目录保留在各工具自己的管理范围内。

清理时检测已知的 Windows 原生 Codex / Claude 进程。运行中或检测失败时跳过对应类别。后端继续检查文件身份、修改时间和独占打开状态。页面提示用户先退出对应程序及后台任务。测试采用隔离目录，覆盖跨目录扫描、过期日志、运行中跳过、重复候选与会话数据保护。

目录参考 [Codex 配置参考](https://learn.chatgpt.com/docs/config-file/config-reference)、[Claude Code 应用数据目录](https://code.claude.com/docs/en/claude-directory)和 [Claude Code 调试日志设置](https://code.claude.com/docs/en/env-vars)。

### 文件检查

前端在工具模块内新增独立面板，负责磁盘选择、扫描进度、预览和确认。Rust 工具模块单独负责枚举磁盘、后台扫描、重新验证及删除。扫描结果使用一次性标识，删除时由后端按该次扫描的文件清单执行，并重新验证文件身份、位置和修改时间。

- 默认状态、切换磁盘和取消扫描均不删除文件，前一次扫描的结果也不能用于新选中的磁盘。
- 日期过新的文件、扫描后发生变化的文件、符号链接、硬链接和目录联接均跳过。文件被占用或权限不足时单独记录，其余选中项继续处理。
- 使用隔离测试目录验证删除范围，覆盖临时目录在非系统盘、扫描后文件被替换、部分删除失败和重复确认等情况。
- 完成页以操作结果说明删除了什么，通过清理前后的磁盘读数说明可用空间变化。

## 验证

- 前端测试覆盖默认系统盘、按类别勾选与筛选、取消确认、仅提交已选文件和丢弃过期结果。
- Windows 隔离目录测试覆盖浏览器缓存的允许范围、浏览器仍运行时跳过、DirectX 缓存、文件年龄与扩展名、磁盘匹配、硬链接、扫描后修改或替换、占用、只读文件，以及重复提交清理计划。

参考 [Windows 磁盘空间清理流程](https://support.microsoft.com/zh-cn/windows/experience/storage-filemanagement/free-up-drive-space-in-windows)、[Chromium 用户数据目录](https://chromium.googlesource.com/chromium/src/%2B/refs/heads/main/docs/user_data_dir.md)、[Edge 用户目录](https://learn.microsoft.com/en-us/deployedge/edge-learnmore-create-user-directory-vars)和 [DirectX 着色器缓存](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12shadercachesession-setdeleteondestroy)。
