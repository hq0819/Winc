//! “工作区”切换的测试：列表位置、折叠、窗口内切换，以及各工作树独立的编辑和 Agent 现场。

use winc_core::Selection;
use winc_editor::git::{Head, Worktree};

use super::*;
use crate::app::agent::{Hit, Opening, Panel, WorktreeAgentState};

fn worktree(path: &Path, branch: &str) -> Worktree {
    Worktree {
        path: path.to_path_buf(),
        head: Some(Head::Branch(branch.to_owned())),
        oid: Some("0123456789abcdef".to_owned()),
        locked: false,
        prunable: false,
    }
}

fn worktree_app(name: &str) -> (App, PathBuf, PathBuf) {
    let root = sample_folder(name);
    let main = root.join("main");
    let linked = root.join("feature");
    std::fs::create_dir_all(&main).unwrap();
    std::fs::create_dir_all(&linked).unwrap();
    let file = main.join("main.rs");
    let lines: String = (0..80).map(|line| format!("line {line}\n")).collect();
    std::fs::write(&file, lines).unwrap();
    let mut app = app_with(&file, false);
    app.config.git_enabled = Some(true);
    app.git.root = Some(main.clone());
    app.git.worktrees = vec![
        worktree(&main, "main"),
        worktree(&linked, "feature/workspaces"),
    ];
    paint(&mut app);
    (app, main, linked)
}

/// 工作区以横向轻标签常驻 Agent 顶部，左侧文件树区域不再重复列表。
#[test]
fn worktrees_are_horizontal_agent_tabs_and_remove_the_sidebar_section() {
    let (mut app, main, linked) = worktree_app("worktree-section");
    app.toggle_agent();
    paint(&mut app);
    let items = app.worktree_items();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].path, main);
    assert_eq!(items[1].path, linked);
    assert!(items[0].main && items[0].current);
    assert!(!items[1].main && !items[1].current);
    assert_eq!(items[0].agent_state, WorktreeAgentState::Idle);
    assert_eq!(items[1].agent_state, WorktreeAgentState::Idle);
    assert_eq!(app.layout.tree.bottom(), app.layout.outline.y);

    let panel = app.agent.as_ref().unwrap();
    let tabs: Vec<_> = panel
        .hits
        .iter()
        .filter_map(|(rect, hit)| {
            matches!(hit, Hit::SelectWorktree(_)).then_some((*rect, hit.clone()))
        })
        .collect();
    assert_eq!(tabs.len(), 2);
    assert!(tabs.windows(2).all(|pair| pair[0].0.right() < pair[1].0.x));
    let linked_tab = tabs
        .iter()
        .find(|(_, hit)| matches!(hit, Hit::SelectWorktree(Some(path)) if path == &linked))
        .unwrap()
        .0;
    click(&mut app, center(linked_tab));
    assert_eq!(app.editor.root(), Some(linked.as_path()));
    let _ = std::fs::remove_dir_all(root_of(&main));
}

/// 点击一个工作树会在同一窗口换入它的文件、光标和滚动位置；切回来后恢复原现场。
/// Parking a running worktree keeps its live state visible in the top tabs.
#[test]
fn worktree_tabs_show_parked_agent_running_state() {
    let (mut app, main, linked) = worktree_app("worktree-agent-status");
    app.toggle_agent();
    app.agent.as_mut().unwrap().opening = Some(Opening {
        request: 1,
        send: false,
        is_new: true,
    });
    app.switch_worktree(&linked);

    app.git.root = Some(main.clone());
    app.git.worktrees = vec![
        worktree(&main, "main"),
        worktree(&linked, "feature/workspaces"),
    ];
    let items = app.worktree_items();
    assert_eq!(items[0].agent_state, WorktreeAgentState::Running);
    assert_eq!(items[1].agent_state, WorktreeAgentState::Idle);
    paint(&mut app);
    assert!(
        app.agent
            .as_ref()
            .unwrap()
            .hits
            .iter()
            .filter(|(_, hit)| matches!(hit, Hit::SelectWorktree(_)))
            .count()
            >= 2
    );
    let _ = std::fs::remove_dir_all(root_of(&main));
}

#[test]
fn switching_worktrees_restores_each_editors_live_context() {
    let (mut app, main, linked) = worktree_app("worktree-switch");
    let linked_file = linked.join("feature.rs");
    let lines: String = (0..80).map(|line| format!("feature {line}\n")).collect();
    std::fs::write(&linked_file, lines).unwrap();
    let main_file = main.join("main.rs");

    let index = app.editor.active.unwrap();
    app.editor.documents[index].selection = Selection::point(7);
    app.editor.documents[index].scroll_line = 1.0;

    app.switch_worktree(&linked);
    assert_eq!(app.editor.root(), Some(linked.as_path()));
    app.open_path(&linked_file);
    let index = app.editor.active.unwrap();
    app.editor.documents[index].selection = Selection::point(12);
    app.editor.documents[index].scroll_line = 2.0;

    // 测试目录没有真实的 `.git`；补回发现结果，模拟 Git 刷新完成后的列表。
    app.git.root = Some(main.clone());
    app.git.worktrees = vec![
        worktree(&main, "main"),
        worktree(&linked, "feature/workspaces"),
    ];
    app.switch_worktree(&main);
    assert_eq!(app.editor.root(), Some(main.as_path()));
    let doc = app.editor.active().unwrap();
    assert_eq!(doc.path.as_deref(), Some(main_file.as_path()));
    assert_eq!(doc.selection, Selection::point(7));
    assert_eq!(doc.scroll_line, 1.0);

    app.git.root = Some(main.clone());
    app.git.worktrees = vec![
        worktree(&main, "main"),
        worktree(&linked, "feature/workspaces"),
    ];
    app.switch_worktree(&linked);
    let doc = app.editor.active().unwrap();
    assert_eq!(doc.path.as_deref(), Some(linked_file.as_path()));
    assert_eq!(doc.selection, Selection::point(12));
    assert_eq!(doc.scroll_line, 2.0);
}

/// 即使关闭了自动保存，显式切换工作区前也会同步保存能安全写入的文件。
#[test]
fn switching_worktrees_saves_named_files_first() {
    let (mut app, main, linked) = worktree_app("worktree-save");
    app.config.auto_save = Some(winc_config::AutoSave::Off);
    app.run(Command::Insert("saved before switch\n".into()));
    assert!(app.editor.active().unwrap().is_dirty());

    app.switch_worktree(&linked);
    let text = std::fs::read_to_string(main.join("main.rs")).unwrap();
    assert!(text.starts_with("saved before switch\n"));
}

/// Agent 草稿随工作树停放；换回时恢复，新工作树从空草稿开始。
#[test]
fn each_worktree_keeps_an_independent_agent_draft() {
    let (mut app, main, linked) = worktree_app("worktree-agent");
    let mut panel = Box::new(Panel::new());
    panel.shown = false;
    panel.field.set_text("main-only draft");
    panel.root = Some(main.clone());
    panel.workspace_root = Some(main.clone());
    panel.git_repo = Some(main.clone());
    app.agent = Some(panel);

    app.switch_worktree(&linked);
    assert_eq!(
        app.agent.as_deref().unwrap().field.text(),
        "",
        "新工作树不应继承另一个工作树的 Agent 草稿"
    );

    app.git.root = Some(main.clone());
    app.git.worktrees = vec![
        worktree(&main, "main"),
        worktree(&linked, "feature/workspaces"),
    ];
    app.switch_worktree(&main);
    assert_eq!(
        app.agent.as_deref().unwrap().field.text(),
        "main-only draft"
    );
}

/// 截图：Agent 顶部横向工作区标签与第二行会话操作。
#[test]
#[ignore = "截图，手动运行"]
fn shoot_worktrees() {
    let (mut app, _main, _linked) = worktree_app("worktree-shot");
    app.toggle_agent();
    paint(&mut app);
    shoot(&mut app, "workspace-worktrees");
}

fn center(rect: Rect) -> (f32, f32) {
    (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
}

fn root_of(path: &Path) -> PathBuf {
    path.parent().unwrap().to_path_buf()
}
