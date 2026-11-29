# 编辑器数据流

## 分层

- `crates/winc-core/src`：文本、字符位置、选区、撤销和编辑算法，无 IO 与 GUI。
- `crates/winc-editor/src`：打开文档、文件加载保存、搜索、工作区、Git 和格式化。
- `crates/winc-app/src/app`：把用户事件转换为编辑器命令并管理应用状态。
- `crates/winc-app/src/view`：只读取文档状态并绘制，不承担编辑规则。

## 关键类型

| 类型 | 入口 |
| --- | --- |
| `Editor` | `crates/winc-editor/src/lib.rs` |
| `Document` | `crates/winc-editor/src/document.rs` |
| `DocumentId` | `crates/winc-editor/src/document.rs` |
| `ProjectSearch` | `crates/winc-editor/src/workspace/project_search.rs` |
| `FileIndex` | `crates/winc-editor/src/workspace/picker.rs` |
| `Prompt` | `crates/winc-editor/src/workspace/prompt.rs` |

## 打开与保存

```text
path
  → Editor::begin_load / LoadJob
  → winc-backend filesystem
  → decoding and binary detection
  → Document Content (Rope or LargeText)
  → Document::finish_load

Document edit
  → revision increments
  → selection/history/cache update
  → Document::save
  → encoding + line ending conversion
  → winc-backend write
```

普通文件通常放在 Rope 中；大文件使用按需读取的 `LargeText`。后台加载和保存
不能让界面阻塞。

## 搜索与提示词

项目搜索由 `winc-search` 执行匹配，`ProjectSearch` 负责打开文件中的结果和
预览状态。文件选择器使用 `FileIndex`。复制为提示词时，
`crates/winc-editor/src/workspace/prompt.rs` 用 Markdown 代码块包装文件，并
受文件数及累计字节限制。

## 不变量

- 模型和编辑命令中的位置使用字符偏移，行号和列号从 0 开始。
- 字节偏移只用于 IO、编码、搜索索引和显式字节长度限制。
- 文本修改必须递增 `Document::revision`，使折叠、列宽、高亮等缓存失效。
- 未保存内容不能被磁盘重载或 Agent 修改静默覆盖。
- `winc-editor` 不依赖窗口或绘制层。
- 搜索和提示词必须跳过二进制或无法无损解码的内容。

## 验证

```text
cargo test -p winc-core
cargo test -p winc-editor
cargo test -p winc-search
cargo test -p winc-app app::snapshot::editor
```

根据修改点继续缩小过滤器；只有跨层数据流改变时才运行整个 workspace 测试。
