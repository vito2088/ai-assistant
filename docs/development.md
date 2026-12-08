# 本地开发流程

## 运行与检查

On Windows, double-click [start-dev.cmd](../start-dev.cmd) in the repository root. The launcher installs missing dependencies with `npm ci`. The first run compiles Rust. Keep the launcher window open while developing. To stop, exit from the app's tray menu or press Ctrl+C in the launcher window.

The development build uses the application ID `com.myassistant.desktop-dev` and localhost port 1432. It has its own todos, notes, and settings. The Windows launcher caches Rust builds in `%LOCALAPPDATA%\my-assistant-dev\target` by default. Set `CARGO_TARGET_DIR` to use another location.

To start it from PowerShell in the repository root:

```powershell
.\start-dev.cmd
```

提交前运行对应的检查。

```powershell
npm test
npm run build
cargo check --locked --manifest-path src-tauri/Cargo.toml
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib
git diff --check
```

## 开发一个功能

1. 在 [后续开发计划](roadmap.md) 或 GitHub Issue 写下用户场景、范围和验收条件。涉及多个模块时先更新 [项目结构](architecture.md) 里的边界。
2. 从所属功能目录开始。把数据校验与持久化放入 Rust 业务模块，在 `src-tauri/src/lib.rs` 登记新增的 IPC 命令。窗口与页面路由留在 `src/app`。
3. 检查旧数据、空列表、错误恢复和全局刷新场景。界面文案更新 `src/shared/locales.ts` 的英文和西班牙文。会落盘的新配置应允许旧配置缺少对应字段。
4. 按实际变化更新功能说明和回归测试，并说明验证过的平台。对新入口至少检查正常使用路径和失败时的反馈。
5. 提交后确认 GitHub 与 Gitee 的目标分支指向同一提交。需要安装包时按 [发布操作](releasing.md) 准备版本与标签。
