<p align="center">
  <img src="./crates/winc-app/assets/icon.svg" alt="winc" width="128" />
</p>

<h1 align="center">Winc Agent</h1>

<p align="center">
  An AI-first, ultra-lightweight human-in-the-loop editor for coding with AI agents (based on <a href="https://github.com/DEEIX-AI/Winc">DEEIX-AI/Winc</a>).
</p>

<p align="center">
  <a href="./README.md">English</a> | <a href="./README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="https://github.com/DEEIX-AI/Winc"><img alt="Upstream" src="https://img.shields.io/badge/Upstream-DEEIX--AI%2FWinc-black" /></a>
  <a href="https://github.com/iwho/Winc/releases"><img alt="Releases" src="https://img.shields.io/badge/Releases-agent--v*-blue" /></a>
  <a href="./LICENSE"><img alt="License" src="https://img.shields.io/badge/License-GPL--3.0--or--later-blue" /></a>
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-b7410e" />
  <img alt="Platforms" src="https://img.shields.io/badge/Platforms-macOS%20%7C%20Linux%20%7C%20Windows-555" />
</p>

<p align="center">
  <a href="https://github.com/iwho/Winc/releases"><img alt="Download Winc Agent" src="./.github/assets/download-en.svg" /></a>
</p>

## Vision & Background

Software development is shifting toward an **AI-first, human-in-the-loop** workflow:
- AI agents take the lead in writing and iterating on code through interactive collaboration;
- Humans still need to **read, understand, review, steer, and refine** AI-generated code at high speed — which calls for a **sub-second, low-memory, instant-response code reader and editor**, paired tightly with native AI agent tooling rather than a multi-gigabyte IDE.

**Winc Agent** is a long-lived derivative of [DEEIX-AI/Winc](https://github.com/DEEIX-AI/Winc) (`GPL-3.0-or-later`). Upstream Winc focuses on staying a pure, ultra-lightweight desktop editor without an integrated Agent sidebar. This fork tracks upstream `dev` on the **`winc-agent`** branch so you get all upstream speed and editing improvements alongside a native AI-first collaboration experience.

## What's New in Winc Agent

- **Native CPU-Rendered Agent Sidebar**: Built directly with Winc's Rust rendering engine (no WebView or Electron), spawning zero background agent processes while closed and preserving Winc's ~0.1s cold start and tiny memory footprint.
- **Multi-Backend Support**: Native **Codex** (`codex app-server`) plus **ACP v1** backends for **Claude** (`claude-agent-acp`) and **Antigravity** (`agy acp`), extensible to other ACP-compatible CLIs.
- **Split Dual-Pane Sessions & Git Worktrees**: Run two Agent sessions side by side in the sidebar, with independent per-pane Git worktree switching and creation.
- **Human-in-the-Loop Review Workflow**:
  - Streaming Markdown with syntax-highlighted code blocks, one-click code copy, tables, and math;
  - Granular approval cards (allow once / session / decline / cancel) and per-turn **Revert checkpoints**;
  - Clickable file references opening directly in the editor or Winc's native side-by-side word-level **Git Diff**, while protecting unsaved editor buffers;
  - **Plan / Review / Compact** flows, session history search/rename/fork, multi-file and image attachments, plus `@` project file and `/` command completion.

> For full architecture, protocol details, shortcuts, and fork sync guidelines, see [Winc Agent Architecture & Setup](crates/winc-agent/README.md).

## Download & Install

### 1. Prebuilt Packages

Download `agent-v*` builds from [GitHub Releases](https://github.com/iwho/Winc/releases) (Windows x64 portable ZIP, macOS arm64, Linux x64).

> [!NOTE]
> Fork builds intentionally disable official `winc.si` in-app auto-updates (omitting update channels and Sparkle bundling) so upstream releases never overwrite your Winc Agent installation.

### 2. Build from Source

Requires Rust `1.99.1` (automatically selected by `rust-toolchain.toml`):

```bash
git clone -b winc-agent https://github.com/iwho/Winc.git
cd Winc
cargo build --locked --release -p winc -p winc-pty
```

Place `winc` and `winc-pty` from `target/release/` in the same directory (on Windows, also fetch ConPTY via `./release/windows/conpty.ps1 -Destination target/release`).

### 3. Prepare Local Agent CLIs

Open the Agent sidebar from the status bar icon and switch backends from the header dropdown:

| Backend | Command launched by Winc | Local setup |
| --- | --- | --- |
| Codex | `codex app-server` | Install Codex CLI and run `codex login` (optionally set `agent.executable` in `config.json`) |
| Claude | `claude-agent-acp` | Run `npm install -g @agentclientprotocol/claude-agent-acp` and configure Claude credentials |
| Antigravity | `agy acp` | Install Antigravity CLI, run `agy acp --login`, and ensure `agy` is in `PATH` |

## Contributing

Contributions toward an **AI-first, human-in-the-loop** coding experience are very welcome:

- **Agent sidebar, ACP backends, UX, and fork packaging**: Open issues or submit pull requests against the **`winc-agent`** branch on `iwho/Winc`. Before submitting, verify all workspace checks (and keep every `.rs` file ≤ 1500 lines):
  ```bash
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets --locked -- -D warnings
  RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
  cargo test --workspace --locked --no-fail-fast
  ```
- **Core editor features and general bugs**: Please consider contributing upstream to [DEEIX-AI/Winc](https://github.com/DEEIX-AI/Winc); upstream changes are regularly merged into `winc-agent` via `dev`.

---

> The sections below are inherited from upstream [DEEIX-AI/Winc](https://github.com/DEEIX-AI/Winc) and describe Winc's core editor performance and capabilities.

## Overview

winc is a desktop editor built with Rust and its own rendering engine. It starts in about a tenth
of a second, stays light with large files open, and responds to every keystroke and scroll at once.

| Measure | Result |
| --- | --- |
| Cold start to first frame | 95 ms |
| Memory with a 100 MB file open | 35 MB |
| Opening a 3.9 GB file with 41 million lines | 154 ms |
| Keystroke to frame | 1.0 ms |
| Frame time while scrolling | 0.6 ms |

Measured on macOS; results vary with hardware and system load.

## Features

| Area | Capabilities |
| --- | --- |
| Editing | Multiple cursors, find and replace, split panes, native input methods, smooth scrolling in gigabyte-sized files, and an experimental Vim mode |
| Syntax | Highlighting for common programming, markup, data, and configuration languages, with lightweight go-to-definition and find usages that need no language server |
| Formatting | Whole-file formatting through rustfmt, Prettier, Black, Ruff, gofmt, and other external tools |
| Preview | Markdown with math and Mermaid diagrams, images, SVG, PDF and LaTeX (macOS and Windows), Word documents, and spreadsheets, with the source one click away |
| Git | Side-by-side diffs with word-level highlights, all uncommitted changes in one tab, staging by hunk, committing selected lines, push, a commit graph, and blame |
| Project | A file tree, quick open, and project search that follows `.gitignore`, in the sidebar or a dialog, with results as a list or a tree |
| Terminal | An integrated terminal with split panes and tab groups that loads project Python environments automatically |
| Remote | Experimental SSH remote: edit, search, format, use Git, and open terminals in folders on Linux, macOS and Windows hosts; on Windows, open folders in WSL distributions |
| Interface | Sixteen built-in light and dark themes, and a complete interface in English and Simplified Chinese |
| Modules | Git, the terminal, and SSH remote can each be turned off; the start page sets up appearance, theme, language, and modules on first launch |
| Updates | Signed in-app updates on all three platforms, with the release notes shown after each update |

On touchscreens, tap to press buttons and place the caret, double-tap to select a word, swipe to
scroll, drag scrollbars and dividers, and hold for 500 ms to open the context menu. On Windows, the
title bar and window edges also respond to touch, with the same snapping as the mouse.

Image, SVG, and PDF previews zoom with Ctrl (⌘ on macOS) and the wheel, a pinch, or Ctrl/⌘ with
`+`, `-`, and `0`, keeping the point under the pointer in place. Scroll or drag to pan, and
double-click to fit the window again.

## Platforms

| Platform | Requirements | Package |
| --- | --- | --- |
| macOS | macOS 11 or later, Apple silicon or Intel | Disk image |
| Linux | x86_64 or ARM64, glibc 2.28 or later, X11 or Wayland | AppImage, deb, rpm, Arch repository |
| Windows | Windows 10 1809 or later, x86_64 | NSIS, MSI, portable ZIP, winget, Scoop |

Download winc from [winc.si](https://winc.si/downloads); every version is on
[GitHub Releases](https://github.com/DEEIX-AI/Winc/releases). winc is developed and tested mainly
on macOS.

On Windows, winc is also available through winget and Scoop. winget installs update in the app;
Scoop installs update with `scoop update winc`.

```powershell
winget install DEEIX-AI.Winc
scoop bucket add extras; scoop install extras/winc
```

On Arch Linux and Arch-based distributions such as CachyOS and Omarchy (x86_64), install winc from
the official repository; it then updates with `sudo pacman -Syu`.

```bash
sudo pacman -S winc
```

To use the signed winc repository instead, run this command. It adds the repository ahead of the
others so that pacman installs and updates winc from it; running it again reorders an earlier setup.

```bash
curl --proto '=https' --tlsv1.2 -fLO https://winc.si/releases/arch/install-arch.sh && sudo bash install-arch.sh
```

The portable ZIP keeps settings and state in the `data` folder beside `winc.exe`. Without that
folder, they are kept in the user profile.

## Command Line

```bash
winc .                  # open the current folder
winc file.rs:12:5       # open a file at a line and column
winc --wait file        # wait until the tab closes, for example as the Git editor
cargo build 2>&1 | winc -   # read standard input
```

The Windows installers, winget, Scoop, and the deb, rpm, and Arch packages put `winc` on `PATH`;
the portable ZIP does not. On macOS, choose **Winc → Install winc Command…** in the menu bar or run
**Shell Command: Install winc Command** from the command palette; for the AppImage, use the command
palette.

On macOS the app is launched by the system and does not inherit the environment of your shell. Run
`winc --new-instance` to keep it.

## Building from Source

winc builds with Rust 1.99.1; `rust-toolchain.toml` selects the toolchain automatically.

```bash
cargo build --locked --release -p winc -p winc-pty
cargo run --locked --release -p winc -- <path>  # omit <path> to start with an empty window
```

Keep the two executables together in `target/release` so Winc can launch the integrated terminal.

For versioning, signing configuration and release workflows, see [Releasing winc](release/README.md).

## Development

```bash
cargo xtask test                    # test the crates changed since HEAD
cargo xtask test --all              # test the whole workspace
cargo clippy --workspace --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo xtask bench                   # measure startup, memory, and scrolling against budgets
```

The interface is written in Rust. Windows come from winit, and rendering is done on the CPU by
[CPUI](https://github.com/DEEIX-AI/cpui)'s renderer, `cpui-render`. On macOS, frames are written
directly to an IOSurface.

The workspace is split into crates by responsibility:

| Crate | Responsibility |
| --- | --- |
| `winc-core` | Text, editing, undo, and diffing, independent of the interface |
| `winc-syntax` | Lexers for syntax highlighting |
| `winc-editor` | Editor logic: documents, file tree, search, Git, and formatting |
| `winc-vim` | Vim mode without the interface: key notation, the command table, parsing, and evaluation |
| `winc-backend` | File system access for local paths and for paths on remote hosts |
| `winc-server` | The server process that runs on a remote host and serves file operations over SSH |
| `winc-watch` | Watches folders on the machine that holds them (WSL distributions, remote hosts) |
| `winc-preview` | Previews for images, SVG, Markdown, PDF, Word documents, and spreadsheets |
| `winc-typeset` | Layout for the Markdown preview |
| `winc-pty` | Terminal emulation and the pseudo-terminal helper process |
| `winc-config` | Configuration and state files |
| `winc-i18n` | Interface strings (Fluent bundles) |
| `winc-version` | The product version, read from the `VERSION` file |
| `winc-app` | The application: windows, events, and views |
| `winc` | The executable's entry point, which only calls into `winc-app` |
| `xtask` | Development automation: tests, benchmarks, and packaging |

## Contributing

Contributions are welcome. Please read [CONTRIBUTING.md](.github/CONTRIBUTING.md) before you open a
pull request, and open it against the `dev` branch. All contributors sign the [Contributor License
Agreement](.github/CLA.md) and follow the [Code of Conduct](.github/CODE_OF_CONDUCT.md). To report a
vulnerability, see [SECURITY.md](.github/SECURITY.md).

## Contact

- Website: [winc.si](https://winc.si)
- Email: [support@deeix.com](mailto:support@deeix.com)
- Telegram: [t.me/deeix_chat](https://t.me/deeix_chat)
- QQ group: 260867503
- X: [@DEEIX_AI](https://x.com/DEEIX_AI)

## Links

- [Rust](https://www.rust-lang.org)
- [DEEIX AI](https://deeix.com)
- [LINUX DO](https://linux.do)

## License

winc is licensed under the [GNU General Public License, version 3](LICENSE) or (at your option) any
later version. Versions before 0.2.0 were released under the Apache License, Version 2.0. See
[NOTICE](NOTICE).
