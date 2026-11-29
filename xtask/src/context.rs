//! Context-routing commands: bounded code lookup and architecture-document checks.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use regex::RegexBuilder;

use crate::root;

const DEFAULT_LIMIT: usize = 20;
const MAX_LIMIT: usize = 100;
const MAX_SOURCE_BYTES: u64 = 1024 * 1024;
const MAX_AGENTS_BYTES: u64 = 8 * 1024;
const MAX_DOC_LINES: usize = 180;

const ARCHITECTURE_DOCS: &[&str] = &[
    "docs/architecture/context-map.md",
    "docs/architecture/agent-runtime.md",
    "docs/architecture/editor-data-flow.md",
    "docs/architecture/syntax-pipeline.md",
];

const AREAS: &[(&str, &[&str])] = &[
    (
        "agent",
        &[
            "crates/winc-agent/src",
            "crates/winc-app/src/app/agent",
            "crates/winc-app/src/app/agent.rs",
            "crates/winc-app/src/view/agent",
            "crates/winc-app/src/view/agent.rs",
            "crates/winc-app/src/app/snapshot/agent.rs",
        ],
    ),
    (
        "app",
        &[
            "crates/winc-app/src/app",
            "crates/winc-app/src/view",
            "crates/winc-preview/src",
            "crates/winc-typeset/src",
        ],
    ),
    (
        "editor",
        &[
            "crates/winc-core/src",
            "crates/winc-editor/src",
            "crates/winc-vim/src",
        ],
    ),
    (
        "search",
        &[
            "crates/winc-search/src",
            "crates/winc-editor/src/workspace",
            "crates/winc-app/src/app/workspace",
        ],
    ),
    (
        "syntax",
        &[
            "crates/winc-syntax/src",
            "crates/winc-syntax/languages",
            "xtask/src/syntax.rs",
            "xtask/src/syntax",
        ],
    ),
    (
        "backend",
        &[
            "crates/winc-backend/src",
            "crates/winc-server/src",
            "crates/winc-watch/src",
        ],
    ),
    (
        "config",
        &[
            "crates/winc-config/src",
            "crates/winc-i18n/src",
            "crates/winc-i18n/locales",
        ],
    ),
];

#[derive(Debug, PartialEq, Eq)]
struct LocateOptions {
    pattern: String,
    area: String,
    limit: usize,
    include_tests: bool,
    include_docs: bool,
    case_sensitive: bool,
}

impl LocateOptions {
    fn parse(args: &[String]) -> Result<Self, String> {
        let Some(pattern) = args.first() else {
            return Err(locate_usage());
        };
        if pattern.starts_with("--") || pattern.trim().is_empty() {
            return Err(locate_usage());
        }

        let mut options = Self {
            pattern: pattern.clone(),
            area: "all".into(),
            limit: DEFAULT_LIMIT,
            include_tests: true,
            include_docs: false,
            case_sensitive: false,
        };
        let mut args = args[1..].iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--area" => {
                    options.area = args
                        .next()
                        .ok_or_else(|| "--area 后面要跟区域名".to_owned())?
                        .clone();
                }
                "--limit" => {
                    let value = args
                        .next()
                        .ok_or_else(|| "--limit 后面要跟正整数".to_owned())?;
                    options.limit = value
                        .parse::<usize>()
                        .map_err(|_| format!("--limit 需要正整数，收到 {value}"))?;
                    if !(1..=MAX_LIMIT).contains(&options.limit) {
                        return Err(format!("--limit 必须位于 1..={MAX_LIMIT}"));
                    }
                }
                "--no-tests" => options.include_tests = false,
                "--docs" => options.include_docs = true,
                "--case-sensitive" => options.case_sensitive = true,
                other if other.starts_with("--area=") => {
                    options.area = other["--area=".len()..].to_owned();
                }
                other if other.starts_with("--limit=") => {
                    let value = &other["--limit=".len()..];
                    options.limit = value
                        .parse::<usize>()
                        .map_err(|_| format!("--limit 需要正整数，收到 {value}"))?;
                    if !(1..=MAX_LIMIT).contains(&options.limit) {
                        return Err(format!("--limit 必须位于 1..={MAX_LIMIT}"));
                    }
                }
                other => return Err(format!("locate 不认识参数 {other}")),
            }
        }
        Ok(options)
    }
}

struct SearchMatch {
    path: String,
    line: usize,
    text: String,
    definition: bool,
    test: bool,
    generated: bool,
}

/// 在限定区域内查找符号或正则表达式，只打印匹配行和位置。
///
/// 定义优先于普通调用，业务代码优先于测试，生成文件最后返回。默认最多
/// 返回 20 条，避免把整个仓库的搜索结果放进模型上下文。
pub fn locate(args: &[String]) -> Result<bool, String> {
    let options = LocateOptions::parse(args)?;
    let roots = if options.area == "all" {
        vec![PathBuf::from("crates"), PathBuf::from("xtask/src")]
    } else {
        AREAS
            .iter()
            .find(|(name, _)| *name == options.area)
            .map(|(_, roots)| roots.iter().map(PathBuf::from).collect())
            .ok_or_else(|| {
                let names = AREAS.iter().map(|(name, _)| *name).collect::<Vec<_>>();
                format!("未知区域 {}；可选 {}", options.area, names.join(", "))
            })?
    };
    let pattern = RegexBuilder::new(&options.pattern)
        .case_insensitive(!options.case_sensitive)
        .build()
        .map_err(|error| format!("无效的正则表达式：{error}"))?;
    if pattern.is_match("") {
        return Err("查询不能匹配空文本".into());
    }

    let root = root();
    let mut files = BTreeSet::new();
    for area in roots {
        collect(&root, &area, options.include_docs, &mut files)?;
    }
    if options.include_docs {
        for path in ["AGENTS.md", "README.md", "README.zh-CN.md"] {
            let path = PathBuf::from(path);
            if root.join(&path).is_file() {
                files.insert(path);
            }
        }
        collect(&root, Path::new("docs/architecture"), true, &mut files)?;
    }

    let mut matches = Vec::new();
    for relative in files {
        let meta = std::fs::metadata(root.join(&relative))
            .map_err(|error| format!("无法读取 {}：{error}", relative.display()))?;
        if meta.len() > MAX_SOURCE_BYTES {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(root.join(&relative)) else {
            continue;
        };
        let path = slash_path(&relative);
        let test = is_test_path(&path);
        if test && !options.include_tests {
            continue;
        }
        let generated = is_generated_path(&path);
        for (index, line) in text.lines().enumerate() {
            if pattern.is_match(line) {
                matches.push(SearchMatch {
                    path: path.clone(),
                    line: index + 1,
                    text: summary(line),
                    definition: is_definition(line),
                    test,
                    generated,
                });
            }
        }
    }
    matches.sort_by(|a, b| {
        (a.generated, a.test, !a.definition, a.path.as_str(), a.line).cmp(&(
            b.generated,
            b.test,
            !b.definition,
            b.path.as_str(),
            b.line,
        ))
    });
    if matches.is_empty() {
        println!(
            "locate: 没有匹配 “{}”（区域 {}）",
            options.pattern, options.area
        );
        return Ok(false);
    }

    let total = matches.len();
    let files = matches
        .iter()
        .map(|item| item.path.as_str())
        .collect::<BTreeSet<_>>()
        .len();
    for item in matches.iter().take(options.limit) {
        let kind = if item.generated {
            "generated"
        } else if item.test {
            "test"
        } else if item.definition {
            "def"
        } else {
            "use"
        };
        println!("{}:{}: [{kind}] {}", item.path, item.line, item.text);
    }
    println!(
        "\n{total} 条匹配，{files} 个文件；显示前 {} 条",
        total.min(options.limit)
    );
    if total > options.limit {
        println!("结果已截断。缩小 --area 或使用更具体的查询。");
    }
    Ok(true)
}

/// 校验架构文档、相对链接、路径示例和 `AGENTS.md` 大小。
pub fn docs(args: &[String]) -> Result<bool, String> {
    if args != ["--check"] {
        return Err("用法：cargo xtask docs --check".into());
    }
    let violations = check_docs(&root())?;
    if violations.is_empty() {
        println!(
            "{} 篇架构文档与 AGENTS.md 均有效。",
            ARCHITECTURE_DOCS.len()
        );
        Ok(true)
    } else {
        Err(violations.join("\n"))
    }
}

fn locate_usage() -> String {
    "用法：cargo xtask locate <符号或正则> [--area agent|app|editor|search|syntax|backend|config|all] [--limit 1..100] [--no-tests] [--docs] [--case-sensitive]".into()
}

fn collect(
    root: &Path,
    relative: &Path,
    include_docs: bool,
    files: &mut BTreeSet<PathBuf>,
) -> Result<(), String> {
    let path = root.join(relative);
    let meta = std::fs::metadata(&path)
        .map_err(|error| format!("无法读取 {}：{error}", relative.display()))?;
    if meta.is_file() {
        if wanted_file(relative, include_docs) {
            files.insert(relative.to_path_buf());
        }
        return Ok(());
    }
    let entries = std::fs::read_dir(&path)
        .map_err(|error| format!("无法读取 {}：{error}", relative.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("无法读取 {}：{error}", relative.display()))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if entry.file_type().is_ok_and(|kind| kind.is_dir())
            && matches!(
                name.as_ref(),
                ".git" | "target" | "node_modules" | "out" | "generated_images"
            )
        {
            continue;
        }
        collect(root, &relative.join(entry.file_name()), include_docs, files)?;
    }
    Ok(())
}

fn wanted_file(path: &Path, include_docs: bool) -> bool {
    path.extension().is_some_and(|extension| extension == "rs")
        || include_docs && path.extension().is_some_and(|extension| extension == "md")
}

fn slash_path(path: &Path) -> String {
    path.iter()
        .map(|part| part.to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn summary(line: &str) -> String {
    let text = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut text = text.chars().take(180).collect::<String>();
    if text.len() < line.trim().len() {
        text.push('…');
    }
    text
}

fn is_definition(line: &str) -> bool {
    let mut code = line.trim_start();
    if let Some(rest) = code.strip_prefix("pub") {
        code = rest.trim_start();
        if code.starts_with('(') {
            code = code
                .find(')')
                .map_or(code, |end| code[end + 1..].trim_start());
        }
    }
    [
        "async fn ",
        "const ",
        "enum ",
        "fn ",
        "impl ",
        "macro_rules! ",
        "mod ",
        "static ",
        "struct ",
        "trait ",
        "type ",
        "union ",
    ]
    .iter()
    .any(|prefix| code.starts_with(prefix))
}

fn is_test_path(path: &str) -> bool {
    path.contains("/tests/")
        || path.contains("/snapshot/")
        || path.ends_with("/tests.rs")
        || path.ends_with("_tests.rs")
}

fn is_generated_path(path: &str) -> bool {
    path.ends_with("/generated.rs") || path.contains("/languages/tests/")
}

fn check_docs(root: &Path) -> Result<Vec<String>, String> {
    let mut violations = Vec::new();
    let agents = root.join("AGENTS.md");
    match std::fs::read_to_string(&agents) {
        Ok(text) => {
            if text.len() as u64 > MAX_AGENTS_BYTES {
                violations.push(format!(
                    "AGENTS.md 为 {} 字节，超过 {} 字节",
                    text.len(),
                    MAX_AGENTS_BYTES
                ));
            }
            for candidate in local_references(&text) {
                if !root.join(&candidate).exists() {
                    violations.push(format!("AGENTS.md 引用了不存在的路径 {candidate}"));
                }
            }
        }
        Err(error) => violations.push(format!("无法读取 AGENTS.md：{error}")),
    }

    for name in ARCHITECTURE_DOCS {
        let path = root.join(name);
        let Ok(text) = std::fs::read_to_string(&path) else {
            violations.push(format!("缺少 {name}"));
            continue;
        };
        let lines = text.lines().count();
        if lines > MAX_DOC_LINES {
            violations.push(format!("{name} 有 {lines} 行，超过 {MAX_DOC_LINES} 行"));
        }
        for candidate in local_references(&text) {
            if !root.join(&candidate).exists() {
                violations.push(format!("{name} 引用了不存在的路径 {candidate}"));
            }
        }
    }

    let map = std::fs::read_to_string(root.join(ARCHITECTURE_DOCS[0])).unwrap_or_default();
    for name in &ARCHITECTURE_DOCS[1..] {
        let file = Path::new(name)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(name);
        if !map.contains(file) {
            violations.push(format!("context-map.md 没有链接 {file}"));
        }
    }
    Ok(violations)
}

fn local_references(text: &str) -> BTreeSet<String> {
    let mut references = BTreeSet::new();
    for part in text.split('`').skip(1).step_by(2) {
        let value = part.trim();
        if local_path(value) {
            references.insert(value.trim_end_matches('/').to_owned());
        }
    }
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        let target = &rest[at + 2..];
        let Some(end) = target.find(')') else {
            break;
        };
        let target = target[..end]
            .split('#')
            .next()
            .unwrap_or_default()
            .trim()
            .trim_matches(['<', '>']);
        if !target.is_empty()
            && !target.contains("://")
            && !target.starts_with('#')
            && !target.starts_with("mailto:")
        {
            references.insert(target.to_owned());
        }
        rest = &target[end + 1..];
    }
    references
}

fn local_path(value: &str) -> bool {
    !value.contains(char::is_whitespace)
        && !value.contains(['*', '{', '}', '<', '>'])
        && [
            "AGENTS.md",
            "Cargo.toml",
            "README.md",
            "README.zh-CN.md",
            "crates/",
            "docs/",
            "xtask/",
            ".github/",
        ]
        .iter()
        .any(|prefix| value == *prefix || value.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definitions_are_ranked_before_uses() {
        assert!(is_definition("pub(crate) fn token_summary() {}"));
        assert!(is_definition("    struct Conversation {"));
        assert!(!is_definition("let summary = token_summary();"));
        assert!(is_test_path("crates/example/src/dfa/tests.rs"));
        assert!(!is_test_path("crates/example/src/dfa.rs"));
    }

    #[test]
    fn locate_parses_bounded_options() {
        let args = [
            "token_summary".to_owned(),
            "--area".to_owned(),
            "agent".to_owned(),
            "--limit=8".to_owned(),
            "--no-tests".to_owned(),
            "--docs".to_owned(),
        ];
        assert_eq!(
            LocateOptions::parse(&args).unwrap(),
            LocateOptions {
                pattern: "token_summary".into(),
                area: "agent".into(),
                limit: 8,
                include_tests: false,
                include_docs: true,
                case_sensitive: false,
            }
        );
        assert!(LocateOptions::parse(&["x".into(), "--limit=0".into()]).is_err());
        assert!(LocateOptions::parse(&[]).is_err());
    }

    #[test]
    fn architecture_docs_match_the_repository() {
        assert_eq!(check_docs(&root()).unwrap(), Vec::<String>::new());
    }
}
