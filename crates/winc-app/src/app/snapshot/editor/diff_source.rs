//! 差异右键菜单的「跳转到源文件」。

use super::*;
use winc_core::Lines;
use winc_editor::diff_view::{DiffSide, DiffView, LEFT, ReadSelection};

#[test]
fn context_menu_opens_the_source_file_at_the_same_line() {
    use crate::app::input::context_menu::{MenuCommand, MenuEntry, diff_menu};

    let menu = diff_menu(true, true, true, true);
    assert!(
        menu.iter()
            .any(|entry| matches!(entry, MenuEntry::Item(MenuCommand::DiffOpenSource, true)))
    );

    let dir = sample_folder("diff-open-source");
    let path = dir.join("sample.rs");
    std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
    let mut app = app_with(&path, false);
    let language = winc_syntax::detect("sample.rs");
    let mut diff = DiffView::new(
        DiffSide::new("HEAD", "one\nold\nthree\n", None, language),
        DiffSide::new("工作区", "one\ntwo\nthree\n", Some(path.clone()), language),
    );
    // 在左侧第 1 行（「old」）放置只读光标；右侧同一行是「two」。
    let start = diff.old.text.line_start(1);
    diff.read_selection = Some(ReadSelection {
        side: LEFT,
        range: (start, start),
    });
    app.editor.show_diff_in(None, "sample.rs", diff);

    app.open_diff_source();

    let doc = app.editor.active().unwrap();
    assert!(doc.diff.is_none(), "应切到文件本身的标签");
    assert_eq!(doc.path.as_deref(), Some(path.as_path()));
    assert_eq!(doc.text().line_of(doc.selection.head), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
