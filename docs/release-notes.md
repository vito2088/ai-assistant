# 小助手 v0.2.6

## 本版更新

- **事项图片与备份** 保存时直接写入本地 PNG 文件。首次启动会先备份旧库，再迁移已有图片。通过「设置 → 高级 → 导出数据」生成一个 ZIP，换电脑时直接导入即可。仍可导入旧版数据库备份。
- **事项和笔记** 支持 Markdown，优化标签操作、事项详情与图片查看、放大和复制。
- **文件管理** 支持复制路径、同名副本和批量冲突处理，返回目录时自动选中并显示刚才进入的文件夹。
- **日常工具** 改进磁盘清理、系统应用图标与加载状态、任务中心和 Git 远程更新提示。本地终端名称可留空自动生成。

## 迁移提示

首次升级请预留图片和数据库备份所需的磁盘空间。请保留数据目录和备份目录中的 `todo-images` 文件夹。跨电脑迁移时使用完整 ZIP。设置文件、系统凭据仍需另行处理。

## 下载安装包

在发行页的 **Assets** 中选择对应系统的安装包。附件附带 `SHA256SUMS.txt`。

| 系统 | 安装包 |
| --- | --- |
| Windows x64 | `my-assistant_0.2.6_windows_x64-setup.exe`（推荐）或 `my-assistant_0.2.6_windows_x64.msi` |
| macOS Apple Silicon | `my-assistant_0.2.6_macos_aarch64.dmg` |
| macOS Intel | `my-assistant_0.2.6_macos_x64.dmg` |
| Linux x64 | `my-assistant_0.2.6_linux_x86_64.AppImage` 或 `my-assistant_0.2.6_linux_amd64.deb` |

Windows 安装包尚未配置代码签名。macOS 使用 ad-hoc 签名，尚未公证。
