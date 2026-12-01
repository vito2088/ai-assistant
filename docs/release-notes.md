# 小助手 v0.2.3

## 本版更新

- **绘画**。在「工具 → 绘画」用画笔、橡皮擦、直线、矩形和椭圆绘制草图。支持颜色、粗细、撤销、重做和保存 PNG。应用运行时切换工具会保留画布。
- **Windows 一键灭屏**。在工具首页确认后关闭显示器，并请求 Windows 在熄屏期间避免空闲睡眠。移动鼠标或按键唤醒显示器后释放电源请求。使用电池的现代待机设备受 Windows 电源策略限制。
- **系统托盘**。点击主窗口右上角 × 会收起窗口并继续运行。可从托盘恢复窗口，或通过托盘菜单退出小助手。
- **截图和录屏**。改进选区边缘命中、工具栏点击和标注反馈，支持方向键微调、Shift 几何约束及实心箭头。自动翻译跟随自动提取文字开关，仍可在截图工具栏手动翻译。

## 下载安装包

在发行页的 **Assets** 中选择对应系统的安装包。附件附带 `SHA256SUMS.txt`。

| 系统 | 安装包 |
| --- | --- |
| Windows x64 | `my-assistant_0.2.3_windows_x64-setup.exe`（推荐）或 `my-assistant_0.2.3_windows_x64.msi` |
| macOS Apple Silicon | `my-assistant_0.2.3_macos_aarch64.dmg` |
| macOS Intel | `my-assistant_0.2.3_macos_x64.dmg` |
| Linux x64 | `my-assistant_0.2.3_linux_x86_64.AppImage` 或 `my-assistant_0.2.3_linux_amd64.deb` |

Windows 安装包尚未配置代码签名。macOS 使用 ad-hoc 签名，尚未公证。
