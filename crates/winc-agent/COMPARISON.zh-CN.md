# Winc Agent 与 Zed 及其他工具的对比

[English](./COMPARISON.md) | 简体中文 · [返回项目主页](../../README.zh-CN.md)

一句话概括核心差异：

> **Zed 是“用 Rust 重写的全功能现代 IDE（目标是替代 VS Code）”；Winc Agent 是“极致轻量的 AI-First 代码阅读、审查与多 Agent 协同工作台”。**

两者同样采用 Rust、原生界面与 `GPL-3.0-or-later` 协议，也同样支持 ACP（Agent Client Protocol），但在**产品定位、渲染架构、体积负担与人机协同取舍**上有着本质区别。

---

## 一、Winc Agent vs Zed 详细对比

| 维度 | Zed | Winc Agent |
| --- | --- | --- |
| **核心定位** | 全功能现代 IDE：重度覆盖手写编码、LSP 语义服务、断点调试器（DAP）、扩展插件生态、多人实时协同 + AI | **AI 写代码优先 + 人高效阅读审查**：刻意不做重型 IDE 插件与后台语义索引，专注极速读码、审查 Diff 与多 Agent 协同 |
| **渲染引擎与环境兼容性** | **GPUI（强依赖 GPU：Metal / Vulkan / DirectX）**，在老旧显卡、虚拟机、远程桌面（RDP）或部分 Linux 显卡驱动下容易受限 | **`cpui-render`（纯 CPU 渲染）**，零显卡驱动依赖，在虚拟机、远程桌面（RDP）、低配机与容器桌面下同样稳定 |
| **轻量级与超大文件表现** | 相比 Electron 编辑器更轻，但开启 LSP 与扩展后内存和后台占用仍偏高，不以 GB 级文件见长 | 约 **0.1 秒冷启动**、打开 100 MB 文件仅约 **35 MB 内存**、3.9 GB（4100 万行）文件约 **154 ms 打开**，无重型 LSP 常驻负担 |
| **内置阅读与预览能力** | 聚焦纯文本/代码编辑本身，缺少开箱即用的复杂富文档与图表预览 | 原生内置 **Markdown（含公式与 Mermaid 图）、PDF、LaTeX、Word 文档、表格、SVG 与图片预览** + 并排词级 Git Diff + 单标签页查看全部未提交改动 |
| **AI 协同方式** | 围绕 Zed 账号体系、Zeta 行内补全与自家 Agent 面板展开（同时支持 ACP） | **100% 纯本地、零账号、无云端绑定**：直接复用本机已登录的 **Codex**（App Server）/ **Claude** / **Antigravity**（ACP v1），内置**侧边栏双分屏并行会话 + 独立 Git Worktree 切换/新建 + 按轮次 Revert 检查点**，关闭侧边栏即释放空闲连接 |

---

## 二、在当前 AI 编程工具版图中的位置

| 维度 | Winc Agent | Zed | Electron AI IDE（如 VS Code / Cursor） | 纯终端 CLI Agent（Codex CLI / Claude Code） |
| --- | --- | --- | --- | --- |
| **启动速度** | 极快（~0.1 s） | 快 | 较慢（数秒） | 极快（CLI） |
| **空载 / 常规内存** | 极低（数十 MB） | 中低（随 LSP 增长） | 高（数 GB 起步） | 极低 |
| **多文件阅读 / 跳转** | 原生极速（无 LSP 轻量跳转） | 完整 LSP + 符号树 | 完整 LSP + 扩展生态 | 无（依赖外部编辑器） |
| **并排词级 Git Diff** | 原生内置 + 单页查看全部改动 | 内置 Diff 视图 | 内置 Diff 视图 | 仅终端文本 Diff |
| **富文档 / Mermaid 预览** | 原生内置 | 较基础 | 需装插件 | 无 |
| **多 Agent 分屏 + Worktree** | 侧边栏原生双分屏 + Worktree 管理 | 多线程面板 | 多窗口 / 扩展 | 需多开终端或外部 tmux |
| **硬件 / 驱动依赖** | 无（纯 CPU 渲染） | 需要 GPU 图形栈 | Chromium GPU / 较重 | 仅终端 |

---

## 三、如何选择？

- **更适合选择 Zed**：
  如果你依然重度依赖**完整的 LSP 语义重构与类型诊断、内置断点调试器（DAP）、丰富插件生态、Tab 行内自动补全**，或需要多人实时在线结对编程。
- **更适合选择纯终端 CLI Agent**：
  如果你极少在本地逐行查看大段代码与文档，全程在 SSH / tmux 纯字符终端中完成工作。
- **更适合选择 Winc Agent**：
  如果你当前已经主要靠 **Codex / Claude / Antigravity** 来写代码，自己把时间花在**理解代码、审查并排 Diff、看 Mermaid 架构图与文档、同时挂着两个 Worktree 并行看管多个 Agent**——同时希望编辑器像记事本一样秒开、只占几十 MB 内存、不装一堆插件，也不想被任何单一 IDE 账号或订阅绑定。
