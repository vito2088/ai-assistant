# 桌面小助手

Windows 原生桌面应用，使用 Rust、GPUI 和 SQLite。编辑器、画板和预览页随程序打包，浏览器使用系统 WebView2。开发和发布都只有一个应用入口。

## 开发

在 Windows x64 上安装 Rust stable MSVC、Visual Studio C++ 构建工具、Windows SDK 和 Node.js 24 或更新版本。首次运行在仓库根目录执行 `npm ci`，随后双击 [start-native.cmd](start-native.cmd)。

| 目录 | 用途 |
| --- | --- |
| [native/src](native/src/) | 主窗口、工作区、后台服务和 Windows 集成 |
| [native/core](native/core/) | SQLite、业务逻辑、备份和旧版数据迁移 |
| [native/protocol](native/protocol/) | 公共命令和 AI 调用接口 |
| [native/packages](native/packages/) | 消息桥和桌宠渲染 |
| [native/web](native/web/) | 内置页面及其共享组件 |
| [native/installer](native/installer/) | Windows x64 安装向导和打包脚本 |
| [native/tests](native/tests/) | 临时实例测试、编辑器测试和迁移清单 |

## 验证和打包

在仓库根目录运行以下命令。打包需要 NSIS 3，未在 PATH 中时用 `-MakeNSIS` 提供完整路径。

```powershell
npm test
python native/tests/parity.py
Set-Location native
cargo test --workspace --locked -- --test-threads=1
./installer/package.ps1
```

推送与 Cargo 包版本一致的 `native-vX.Y.Z` 标签会触发 Windows 安装包发布。普通分支推送不创建 Release。设置中的更新检查只识别平台匹配的原生安装程序。用户点击下载后，应用校验发布资产的大小和 SHA-256，再打开安装向导。请保存工作并退出应用后继续安装。

## 数据和截图

原生数据库位于 `%APPDATA%\com.myassistant.native`。首次从旧版切换可在「设置 → 本地数据」选择完整导入。导入只读访问旧库，追加到原生库，重启后加载新的书签和终端档案。

截图草稿默认关闭。启用复制留存后，可单独选择保留原图和标注。此时本机的 `.layers` 文件包含遮挡前的原始选区，请勿分享。草稿库中选择「重新标注」可继续编辑，旧 PNG 作为平面底图打开。另存只导出合成 PNG，删除草稿会同时删除图层。

[使用说明](native/README.md) · [架构](native/docs/architecture.md) · [命令协议](native/docs/automation.md) · [迁移对照](native/docs/parity.md) · [许可证](LICENSE)
