# 语法高亮流水线

## 构建期

语言定义位于 `crates/winc-syntax/languages`。`xtask` 读取 `.syntax` 文件、基础
模式和共享规则，将其编译成 DFA 规则数据。

```text
.syntax definitions
  → xtask/src/syntax/parse.rs
  → xtask/src/syntax/compile.rs
  → crates/winc-syntax/src/dfa/rules.bin
  → crates/winc-syntax/src/lang/generated.rs
```

`crates/winc-syntax/src/lang/generated.rs` 和
`crates/winc-syntax/src/dfa/rules.bin` 是生成产物。修改语言行为时编辑定义，
然后运行生成命令，不要手工修补产物。

## 运行期

```text
file name / first line
  → Language detection
  → Highlighter line state cache
  → dfa matching
  → Token ranges
  → winc-app theme colors
  → view rendering
```

`Highlighter` 缓存行首状态。文本变化后从修改行开始失效；跳到文件后部时使用
有界的后推或近邻状态，避免每次都从第 0 行扫描。

## 关键路径

| 职责 | 入口 |
| --- | --- |
| 语言注册和识别 | `crates/winc-syntax/src/lang.rs` |
| 行状态与 token | `crates/winc-syntax/src/lexer.rs` |
| DFA 运行时 | `crates/winc-syntax/src/dfa.rs` |
| 规则编译 | `xtask/src/syntax/compile.rs` |
| 规则解析 | `xtask/src/syntax/parse.rs` |
| 生成命令 | `xtask/src/syntax.rs` |

## 不变量

- 生成文件必须与 `.syntax` 定义一致。
- 基础模式之间不能形成循环。
- 不支持的回溯、后行断言和会匹配空串的规则在构建期失败。
- 运行时按 UTF-8 字节处理文本，返回的 token 区间必须落在合法边界内。
- 语法层只产出 token 类别，不依赖主题或绘制。

## 验证

```text
cargo xtask syntax --check
cargo test -p winc-syntax
```

需要更新高亮快照时使用 `cargo xtask syntax --bless`，并检查生成的 token 差异
是否对应规则变化。
