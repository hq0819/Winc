# Winc Agent vs Zed & Other Tools

English | [简体中文](./COMPARISON.zh-CN.md) · [Back to Project Home](../../README.md)

In one sentence:

> **Zed is a full-featured modern IDE rewritten in Rust (aiming to replace VS Code); Winc Agent is an ultra-lightweight, AI-first workbench built for fast code reading, diff review, and multi-agent collaboration.**

Both share Rust, native UI, `GPL-3.0-or-later`, and ACP (Agent Client Protocol) support, yet they take fundamentally different paths in product scope, rendering architecture, resource budget, and human-in-the-loop workflow.

---

## 1. Winc Agent vs Zed

| Dimension | Zed | Winc Agent |
| --- | --- | --- |
| **Core Positioning** | Full-featured modern IDE covering manual typing, heavy LSP servers, debugger (DAP), extension ecosystem, real-time multiplayer editing + AI | **AI-first coding + fast human review**: intentionally skips heavy IDE plugin ecosystems and background semantic indexing to focus on instant code reading, diff review, and multi-agent control |
| **Renderer & Environment Compatibility** | **GPUI (GPU-dependent: Metal / Vulkan / DirectX)**, which can hit friction on older GPUs, VMs, Remote Desktop (RDP), or tricky Linux driver setups | **`cpui-render` (pure CPU rendering)** with zero GPU driver requirements, running consistently across local machines, VMs, and RDP sessions |
| **Footprint & Large Files** | Lighter than Electron IDEs, yet LSP servers and extensions still add noticeable memory and background load | ~**0.1s cold start**, ~**35 MB RAM** with a 100 MB file open, ~**154 ms** to open a 3.9 GB / 41M-line file, with no heavy LSP overhead |
| **Built-in Reading & Preview** | Focused on code editing without built-in rich document/diagram viewers | Native **Markdown (with math & Mermaid diagrams), PDF, LaTeX, Word documents, spreadsheets, SVG, and image previews**, plus side-by-side word-level Git Diff and all uncommitted changes in one tab |
| **AI Collaboration Model** | Centered around Zed accounts, Zeta inline completions, and Zed's agent panel (with ACP support) | **100% local, zero accounts, no cloud lock-in**: directly reuses your local **Codex** (`app-server`), **Claude**, and **Antigravity** (`ACP v1`) logins, featuring **split dual-pane sessions, per-pane Git Worktree switching/creation, per-turn Revert checkpoints**, and zero idle agent processes when closed |

---

## 2. Where Winc Agent Fits in the Tooling Landscape

| Dimension | Winc Agent | Zed | Electron AI IDEs (VS Code / Cursor) | Terminal CLI Agents (Codex CLI / Claude Code) |
| --- | --- | --- | --- | --- |
| **Startup Time** | Instant (~0.1s) | Fast | Slow (several seconds) | Instant (CLI) |
| **Baseline Memory** | Very low (tens of MB) | Low-to-moderate (grows with LSPs) | High (multi-GB) | Very low |
| **Multi-File Reading & Jump** | Native fast jump & search (no LSP needed) | Full LSP + symbol tree | Full LSP + extensions | None (needs external editor) |
| **Side-by-Side Word Diff** | Built-in + all changes in one tab | Built-in diff view | Built-in diff view | Plain terminal unified diff |
| **Rich Docs & Mermaid Preview** | Built-in | Basic | Requires extensions | None |
| **Dual-Pane Agents + Worktrees** | Native sidebar split + Worktree control | Multi-thread panel | Multiple windows / extensions | Multiple terminal tabs / tmux |
| **GPU / Driver Dependency** | None (CPU rendered) | Requires GPU stack | Chromium GPU / heavy | Terminal only |

---

## 3. How to Choose

- **Choose Zed if**:
  You still rely heavily on **full LSP type diagnostics and semantic refactoring, an integrated step-through debugger (DAP), rich editor extensions, Tab inline completion**, or real-time multiplayer pair programming.
- **Choose pure terminal CLI agents if**:
  You rarely inspect large diffs or rich technical docs locally and prefer doing everything inside an SSH / tmux terminal.
- **Choose Winc Agent if**:
  **Codex / Claude / Antigravity** already write most of your code and your primary job is **reading code, reviewing side-by-side diffs, inspecting Mermaid diagrams and docs, and steering two parallel Worktree sessions**—and you want an editor that opens in 0.1s, stays in tens of MB of RAM, requires zero plugins, and never locks you into an IDE account or subscription.
