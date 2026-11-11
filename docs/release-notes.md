# 小助手 v0.2.2

发布日期：2026-11-11。

## 下载与安装

在本页 **Assets** 中选择安装包；`Source code` 是源码。

| 系统 | 安装包 |
| --- | --- |
| Windows x64 | `my-assistant_0.2.2_windows_x64-setup.exe`（推荐）或 `my-assistant_0.2.2_windows_x64.msi` |
| macOS Apple Silicon | `my-assistant_0.2.2_macos_aarch64.dmg` |
| macOS Intel | `my-assistant_0.2.2_macos_x64.dmg` |
| Linux x64 | `my-assistant_0.2.2_linux_x86_64.AppImage` 或 `my-assistant_0.2.2_linux_amd64.deb` |

附件提供 `SHA256SUMS.txt` 校验清单。安装包仅在 [GitHub Releases](https://github.com/vito2088/ai-assistant/releases/latest) 提供，Gitee 仅同步源码与版本标签。

## 本版更新

- **屏幕取色**：工具首页新增取色入口，可选取屏幕上的像素，确认后自动复制大写 `#RRGGBB`，直接粘贴到编辑器或设计软件。取消不会改动原剪贴板。
- **Windows 原生放大镜**：一次捕获整个虚拟桌面，支持多显示器及负坐标；放大预览跟随鼠标，靠近屏幕边缘时自动避让，中心框对应实际取色像素。左键复制，右键或 Esc 取消。
- **滚轮放大与缩小**：Windows 取色时，向上滚动放大、向下滚动缩小，支持 3×～25×，默认 9×，浮层显示当前倍率。放大镜外框大小固定，中心像素始终对齐，支持触控板小幅滚动累计输入。
- **色值与最近记录**：展示 HEX、RGB 和色块，可再次复制最近一次结果；本次应用会话保留最近 8 个不重复的颜色，点击色块即可复制。
- **系统适配**：macOS 接入 AppKit 系统取色器，转换为 sRGB 后复制；Linux 接入桌面门户 PickColor 并写入系统剪贴板。浏览器开发预览使用支持的 EyeDropper 接口。
- **设置与文档**：取色默认显示在功能树中，可隐藏和拖动排序；兼容旧配置并校验新功能的保存。补充中英文 README 和 [屏幕取色说明](https://github.com/vito2088/ai-assistant/blob/main/docs/color-picker.md)。

取色在本机完成，不调用 AI，不保存或上传屏幕图像。原有文档、工作台、AI 协作、终端与 SSH、截图、录屏及提醒功能继续保留。

## 平台与验证

Windows 已实测取色、默认复制、取消后保留剪贴板及直接粘贴。缩放测试覆盖双向滚动、累计输入、倍率上下限、中心像素对齐及预览完整覆盖；本地 86 项前端测试、85 项 Rust 测试、13 个安装快捷方式场景全部通过，生产构建和版本一致性检查通过。

Windows 的取色、截图与录屏互斥，须完成当前操作后再开启另一项。macOS / Linux 使用系统取色器，滚轮行为由系统决定；Linux 需要提供 PickColor 的 xdg-desktop-portal 后端。macOS / Linux 的实际取色与系统权限仍需在对应设备验证。

Windows 安装包尚未配置代码签名；macOS 使用 ad-hoc 签名，尚无 Developer ID 公证。
