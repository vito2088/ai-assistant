# 原生版开发约定

开始前阅读 [架构说明](docs/architecture.md) 和 [公共命令协议](docs/automation.md)。以下约定适用于本目录后续功能。

- 按 [混合架构](docs/hybrid.md) 和 [功能对照](docs/parity.md) 逐项迁移。新版不保留启动旧版的入口。未完成的功能记录在对照表中。不要恢复桌面小图标或悬浮球。普通最小化、紧凑列表和托盘是独立功能。
- 新增面向用户的功能时，同时规划 GUI、公共命令、数据查询和可观察的结果。把命令写进 `protocol/`，接入分发和 `describe`。涉及用户确认的最终动作留在界面，文档说明限制。
- Windows 主窗口沿用 GPUI Kit 自绘标题栏，保留拖动区和窗口按钮。调整外壳后检查实际窗口截图，避免重新显示系统默认标题栏。临时实例要有清晰标识。
- 主侧栏沿用现有一级栏目及底部设置。子页优先放在内容区顶部。在 navigation.rs 的 groups() 维护顺序和归属，同步检查脚本的 navigation 返回值。内置 Web 页面与外部浏览器隔离，禁止向网页开放完整控制协议。
- 代码和 AI 工具用命令调用业务能力。不要把坐标、控件顺序、任意脚本或数据库 SQL 作为公共协议。敏感信息不通过状态查询、日志或截图示例泄露。
- 脚本控制默认关闭。仅允许截取所属实例的应用窗口。对模型返回的网页操作校验当前标签和快照，保留用户确认。
- 新模块按 `docs/architecture.md` 分目录。同步维护文档、命令示例、成功和拒绝路径的测试。
- 在本目录运行 `cargo build --locked`、`cargo test --workspace --locked -- --test-threads=1`。更改导航、应用、项目搜索或计算器时运行 `python tests/tools.py`。更改日程或窗口布局后运行 `python tests/planner.py`。调整脚本或 WebView2 时在 Windows 上运行 `python scripts/assistant.py` 和 `python tests/webview.py`。设置编译缓存的方法见 README。
