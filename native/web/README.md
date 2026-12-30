# 内置 Web 页面

这里存放独立入口。通信统一通过 [web-bridge](../packages/web-bridge/README.md) 完成。复用仓库根目录的 TypeScript、esbuild 及依赖。

| 页面 | 优先复用的现有代码 |
| --- | --- |
| [本地媒体](pages/media/main.ts) | 内置音视频控件，专用媒体地址和受限状态通信 |
| [Markdown](pages/markdown/README.md) | [markdown.ts](lib/features/documents/markdown.ts) |
| [AI 协作](pages/ai/README.md) | [协作工作区](../src/workspace/collaboration.rs) |
| [编辑器](pages/editor/README.md) | [编辑器](lib/features/code-editor/editor-engine.ts) |
| [画板](pages/drawing/main.ts) | [drawing.ts](lib/features/tools/drawing.ts) |

Cargo 通过 build.rs 和 build.mjs 将编辑器、Markdown 和画板打包到 OUT_DIR，由 Rust 嵌入。AI 对话界面由 GPUI 实现。生产运行不依赖 Node、开发服务器或旧版程序。

页面只渲染内容区，不重复创建标题栏、主导航或窗口控制按钮。共享组件通过参数接收服务，避免导入整个 `src/app/main.ts`。
