//! Agent panel state, event, worktree, and rendering tests.

use super::*;
use crate::app::snapshot::{blank_app, paint};

fn test_panel(size: usize) -> (App, TurnKey) {
    let mut app = blank_app(false);
    app.toggle_agent();
    let panel = app.agent.as_mut().unwrap();
    panel.opening = Some(Opening {
        request: 1,
        send: false,
        is_new: true,
    });
    let key = TurnKey {
        session: "sample".into(),
        turn: "turn".into(),
    };
    panel.event(Event::SessionOpened(
        1,
        Session {
            id: key.session.clone(),
            cwd: PathBuf::new(),
            title: "Winc · Agent transcript".into(),
            model: None,
            effort: None,
        },
        Vec::new(),
        None,
    ));
    panel.connection = Connection::Ready;
    panel.error = None;
    for index in 0..size {
        panel.event(Event::Delta(
            key.clone(),
            index.to_string(),
            DeltaKind::Message,
            format!("消息 {index} · reply with `code`."),
        ));
    }
    (app, key)
}

fn test_temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("winc-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn app_in_dir(path: &Path) -> App {
    let mut app = blank_app(false);
    app.editor.open_folder(path).unwrap();
    app.relayout();
    app
}

fn click_hit(app: &mut App, predicate: impl Fn(&Hit) -> bool) {
    paint(app);
    let rect = app
        .agent
        .as_ref()
        .unwrap()
        .hits
        .iter()
        .find_map(|(rect, hit)| predicate(hit).then_some(*rect))
        .expect("expected matching Hit rect");
    assert!(app.agent_click(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5));
}

mod actions;
mod models;
mod provider;
mod transcript;
mod worktrees;

pub(super) use provider::RICH;
pub(super) use worktrees::RecordingProvider;

#[test]
fn diff_questions_keep_editor_focus_and_run_in_an_independent_fifo() {
    use crate::app::input::context_menu::{MenuCommand, MenuEntry, MenuTarget};
    use winc_editor::diff_view::{DiffSide, DiffView, ReadSelection};

    let dir = test_temp_dir("diff-follow-up");
    let root = winc_config::files::canonicalize(&dir).unwrap();
    let path = root.join("tracked.rs");
    let old = "one\nold value\n";
    let new = "one\nnew value\n";
    let mut app = app_in_dir(&root);
    let language = winc_syntax::detect("tracked.rs");
    let mut diff = DiffView::new(
        DiffSide::new("before", old, None, language),
        DiffSide::new("after", new, Some(path), language),
    );
    let (provider, commands, events) = RecordingProvider::new();
    let mut panel = Panel::new();
    panel.shown = false;
    panel.root = Some(root.clone());
    panel.workspace_root = Some(root.clone());
    panel.connection = Connection::Ready;
    panel.provider = Some(Box::new(provider));
    let session = |id: &str| Session {
        id: id.into(),
        cwd: root.clone(),
        title: String::new(),
        model: None,
        effort: None,
    };
    let mut main = Conversation::new(session("main"));
    main.loaded = true;
    main.running = Some(TurnKey {
        session: "main".into(),
        turn: "main-turn".into(),
    });
    panel.conversations.insert("main".into(), main);
    panel.select("main".into());
    panel.field.set_text("Keep this draft");
    app.agent = Some(Box::new(panel));

    diff.read_selection = Some(ReadSelection {
        side: 0,
        range: (4, 13),
    });
    app.editor.show_diff_in(None, "tracked.rs", diff);
    let doc = app.editor.active().unwrap().id;
    for question in ["Why this change?", "What calls it?"] {
        app.open_context_menu(MenuTarget::Diff(doc, false), (240.0, 120.0));
        assert!(
            app.overlays
                .context_menu
                .as_ref()
                .unwrap()
                .entries
                .iter()
                .any(|entry| { matches!(entry, MenuEntry::Item(MenuCommand::AskAgent, true)) })
        );
        app.run_menu_command(MenuCommand::AskAgent);
        assert_eq!(app.focus, Focus::Prompt);
        paint(&mut app);
        app.bars.goto_input.as_mut().unwrap().set_text(question);
        app.submit_prompt();
        assert_eq!(app.focus, Focus::Editor);
        assert_eq!(app.editor.active().unwrap().id, doc);
        assert!(!app.agent.as_ref().unwrap().shown);
    }
    assert!(matches!(
        commands.borrow().as_slice(),
        [(1, Command::NewReadOnlySession)]
    ));
    events.borrow_mut().push(Event::SessionOpened(
        1,
        session("questions"),
        Vec::new(),
        None,
    ));
    app.poll_agent();
    assert!(
        matches!(&commands.borrow()[1], (2, Command::Send { session, text, .. })
        if session == "questions" && text.starts_with("Why this change?")
            && text.contains("tracked.rs:2") && text.contains("old value"))
    );
    assert_eq!(commands.borrow().len(), 2);
    let key = TurnKey {
        session: "questions".into(),
        turn: "first".into(),
    };
    events.borrow_mut().extend([
        Event::TurnStarted(Some(2), key.clone()),
        Event::Item(
            key.clone(),
            Item {
                id: "question".into(),
                kind: ItemKind::User,
                text: "Why this change?\n\nSelected diff text (before), tracked.rs:2:\nold value"
                    .into(),
                output: String::new(),
                status: String::new(),
                files: Vec::new(),
                file_stats: Vec::new(),
                images: Vec::new(),
            },
            true,
        ),
        Event::Delta(
            key.clone(),
            "reply".into(),
            DeltaKind::Message,
            "Answer one".into(),
        ),
    ]);
    app.poll_agent();
    assert_eq!(commands.borrow().len(), 2);
    events
        .borrow_mut()
        .push(Event::TurnEnded(key, TurnStatus::Completed));
    app.poll_agent();
    assert!(
        matches!(&commands.borrow()[2], (3, Command::Send { text, .. })
        if text.starts_with("What calls it?"))
    );

    let panel = app.agent.as_ref().unwrap();
    assert_eq!(panel.selected.as_deref(), Some("main"));
    assert!(panel.current().unwrap().running.is_some());
    assert_eq!(panel.field.text(), "Keep this draft");
    app.toggle_agent();
    click_hit(&mut app, |hit| matches!(hit, Hit::FollowUp));
    let panel = app.agent.as_ref().unwrap();
    assert!(panel.in_follow_up());
    assert!(
        panel
            .current()
            .unwrap()
            .transcript
            .cards
            .iter()
            .any(|card| card.item.text == "Answer one")
    );
    app.new_file();
    assert_ne!(app.editor.active().unwrap().id, doc);
    click_hit(&mut app, |hit| matches!(hit, Hit::ReturnToFollowUpDiff));
    assert_eq!(app.editor.active().unwrap().id, doc);
    assert_eq!(app.focus, Focus::Editor);
    click_hit(&mut app, |hit| matches!(hit, Hit::DraftFromFollowUp(_)));
    let panel = app.agent.as_ref().unwrap();
    assert_eq!(panel.selected.as_deref(), Some("main"));
    assert_eq!(panel.field.text(), "Keep this draft");
    assert_eq!(app.focus, Focus::Agent);
    assert_eq!(commands.borrow().len(), 3);
    assert_eq!(panel.attachments.len(), 1);
    let mut context = String::new();
    panel.attachments[0].append_to(&mut context);
    for included in ["Why this change?", "old value", "Answer one"] {
        assert!(context.contains(included));
    }
    assert!(!context.contains("What calls it?"));
    click_hit(&mut app, |hit| matches!(hit, Hit::Detach(0)));
    let panel = app.agent.as_mut().unwrap();
    assert!(panel.attachments.is_empty());
    panel.field.set_text("");
    click_hit(&mut app, |hit| matches!(hit, Hit::FollowUp));
    click_hit(&mut app, |hit| matches!(hit, Hit::DraftFromFollowUp(_)));
    let panel = app.agent.as_ref().unwrap();
    assert_eq!(panel.field.text(), t!("agent-follow-up-draft-text"));
    assert_eq!(commands.borrow().len(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pet_anchors_to_composer_and_keeps_its_drag_position_when_reopened() {
    let (mut app, turn) = test_panel(0);
    app.config.agent_show_pet = Some(true);
    app.agent.as_mut().unwrap().field.set_text("draft");
    paint(&mut app);
    let bounds = app.agent_rects().body;
    let send_button = |app: &App| {
        app.agent
            .as_ref()
            .unwrap()
            .hits
            .iter()
            .find_map(|(rect, hit)| matches!(hit, Hit::Send).then_some(*rect))
            .unwrap()
    };
    let send = send_button(&app);
    let pet = app.agent_pet.rect;
    assert_eq!(pet.w, 44.0);
    assert!((pet.right() - send.right()).abs() <= 0.5);
    assert!((pet.bottom() - send.y).abs() <= 0.5);
    app.agent
        .as_mut()
        .unwrap()
        .event(Event::TurnStarted(None, turn));
    paint(&mut app);
    assert_eq!(send_button(&app), send);
    assert_eq!(app.agent_pet.rect, pet);

    let grab = (10.0, 12.0);
    app.on_mouse_move(pet.x + grab.0, pet.y + grab.1);
    app.on_mouse_down(winit::event::MouseButton::Left);
    let Drag::AgentPet(actual_grab) = app.pointer.drag else {
        panic!("press did not start the pet drag");
    };
    assert_eq!(actual_grab, grab);
    app.on_mouse_move(pet.x + grab.0 - 10.0, pet.y + grab.1);
    app.on_mouse_up(winit::event::MouseButton::Left);
    assert_eq!(app.agent_pet.rect.x, pet.x - 10.0);

    app.on_mouse_down(winit::event::MouseButton::Left);
    app.on_mouse_move(bounds.right() + 100.0, bounds.y - 100.0);
    app.on_mouse_up(winit::event::MouseButton::Left);
    paint(&mut app);
    let parked = app.agent_pet.rect;
    assert_eq!(parked.right(), bounds.right());
    assert_eq!(parked.y, bounds.y);

    app.toggle_agent();
    assert_eq!(app.agent_pet.rect.w, 0.0);
    assert!(matches!(app.pointer.drag, Drag::None));
    app.toggle_agent();
    paint(&mut app);
    assert_eq!(app.agent_pet.rect, parked);
    app.drag_agent_pet(pet.x + grab.0 - 4.0, pet.y + grab.1, grab);
    app.release_agent_pet();
    assert_eq!(app.agent_pet.rect, pet);

    let field_width = app.agent.as_ref().unwrap().field.view.area.w;
    app.config.agent_show_pet = Some(false);
    assert_eq!(app.agent_pet_timer(Instant::now()), None);
    paint(&mut app);
    assert_eq!(app.agent_pet.rect.w, 0.0);
    assert!(app.agent.as_ref().unwrap().field.view.area.w > field_width);
    app.config.agent_show_pet = Some(true);
    paint(&mut app);
    assert_eq!(app.agent_pet.rect, pet);
}

#[test]
fn double_clicking_the_pet_opens_and_closes_the_plan_side_chat() {
    use winit::event::MouseButton;

    let (mut app, _) = test_panel(0);
    app.config.agent_show_pet = Some(true);
    paint(&mut app);
    let click_pet = |app: &mut App| {
        let pet = app.agent_pet.rect;
        assert!(pet.w > 0.0);
        app.on_mouse_move(pet.x + pet.w / 2.0, pet.y + pet.h / 2.0);
        app.on_mouse_down(MouseButton::Left);
        app.on_mouse_up(MouseButton::Left);
    };

    click_pet(&mut app);
    assert!(!app.agent_split.open);
    click_pet(&mut app);
    assert!(app.agent_split.open);
    assert!(app.agent_split.peer.as_ref().unwrap().plan_only);

    paint(&mut app);
    click_pet(&mut app);
    click_pet(&mut app);
    assert!(app.agent_split.open);

    let (_, _, right) = app.agent_split_rects().unwrap();
    app.focus_agent_pane_at(right.x + right.w / 2.0, right.y + right.h / 2.0);
    assert!(app.agent_split.focus_right);
    app.agent.as_mut().unwrap().field.set_text("side draft");
    paint(&mut app);
    click_pet(&mut app);
    assert!(app.agent_split.open);
    click_pet(&mut app);
    assert!(!app.agent_split.open);
    assert!(app.agent.as_ref().unwrap().shown);
    assert_eq!(
        app.agent_split.peer.as_ref().unwrap().field.text(),
        "side draft"
    );
}

#[test]
fn dismissing_agent_closes_the_side_chat_before_the_main_panel() {
    let (mut app, _) = test_panel(0);
    app.toggle_agent_split();
    assert!(app.agent_split.open);

    app.dismiss_agent();
    assert!(!app.agent_split.open);
    assert!(app.agent.as_ref().unwrap().shown);

    app.dismiss_agent();
    assert!(!app.agent.as_ref().unwrap().shown);
}

#[test]
fn split_maximizes_agent_and_restores_the_previous_layout() {
    for initially_maximized in [false, true] {
        let (mut app, _) = test_panel(0);
        app.agent.as_mut().unwrap().maximized = initially_maximized;
        app.relayout();
        let original_body = app.agent_rects().body;
        let original_top_bar = app.layout.top_bar;

        app.toggle_agent_split();
        assert_eq!(app.agent_rects().body.w, app.layout.editor.w);
        let (left, _, right) = app.agent_split_rects().unwrap();
        assert_eq!(left.y, app.layout.top_bar.bottom());
        assert_eq!(right.y, left.y);
        app.focus_agent_pane_at(right.x + 1.0, right.y + 1.0);
        assert!(app.agent_split.focus_right);

        app.dismiss_agent();
        assert!(!app.agent_split.open);
        assert_eq!(app.agent_rects().body, original_body);
        assert_eq!(app.layout.top_bar, original_top_bar);
    }
}

#[test]
fn closing_the_project_hides_and_disconnects_the_agent_panels() {
    let dir = test_temp_dir("agent-close-project");
    let mut app = app_in_dir(&dir);
    app.toggle_agent();
    app.agent_split.open = true;
    app.ensure_agent_peer();
    let session = Session {
        id: "s".into(),
        cwd: dir.clone(),
        title: "S".into(),
        model: None,
        effort: None,
    };
    {
        let (provider, _, _) = RecordingProvider::new();
        let panel = app.agent.as_mut().unwrap();
        panel.provider = Some(Box::new(provider));
        panel.connection = Connection::Ready;
        panel.root = Some(dir.clone());
        panel.workspace_root = Some(dir.clone());
        panel
            .conversations
            .insert("s".into(), Conversation::new(session.clone()));
        panel.selected = Some("s".into());
    }
    {
        let (provider, _, _) = RecordingProvider::new();
        let peer = app.agent_split.peer.as_mut().unwrap();
        peer.provider = Some(Box::new(provider));
        peer.connection = Connection::Ready;
        peer.root = Some(dir.clone());
        peer.workspace_root = Some(dir.clone());
        peer.conversations
            .insert("s".into(), Conversation::new(session));
    }

    // 模拟用户点击右侧规划面板，使 `App.agent` 指向规划面板。
    app.swap_agent_panes();
    assert!(app.agent_split.focus_right);
    assert!(app.agent.as_ref().unwrap().plan_only);

    app.close_folder_now();

    assert!(app.editor.workspace.is_none());
    assert!(!app.agent_split.open);
    assert!(!app.agent_split.focus_right);
    // 关闭后 `App.agent` 仍是执行面板，重开时不会把规划面板当成主面板。
    assert!(!app.agent.as_ref().unwrap().plan_only);
    for panel in [
        app.agent.as_deref().unwrap(),
        app.agent_split.peer.as_deref().unwrap(),
    ] {
        assert!(!panel.shown);
        assert!(panel.provider.is_none());
        assert!(panel.root.is_none());
        assert!(panel.workspace_root.is_none());
        assert!(panel.conversations.is_empty());
        assert!(matches!(panel.connection, Connection::Unavailable));
    }

    // 重新打开并开分屏：左仍是执行面板，右仍是规划面板。
    app.toggle_agent();
    app.toggle_agent_split();
    assert!(!app.agent.as_ref().unwrap().plan_only);
    assert!(app.agent_split.peer.as_ref().unwrap().plan_only);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn switching_projects_also_reconnects_the_split_agent_pane() {
    let dir_a = test_temp_dir("agent-split-project-a");
    let dir_b = test_temp_dir("agent-split-project-b");
    let mut app = app_in_dir(&dir_a);
    app.toggle_agent();
    app.agent_split.open = true;
    app.ensure_agent_peer();
    let session = |id: &str, cwd: &Path, title: &str| Session {
        id: id.into(),
        cwd: cwd.to_path_buf(),
        title: title.into(),
        model: None,
        effort: None,
    };
    {
        let (provider, _, _) = RecordingProvider::new();
        let panel = app.agent.as_mut().unwrap();
        panel.provider = Some(Box::new(provider));
        panel.connection = Connection::Ready;
        panel.conversations.insert(
            "a-session".into(),
            Conversation::new(session("a-session", &dir_a, "A")),
        );
        panel.selected = Some("a-session".into());
    }
    {
        let (provider, _, _) = RecordingProvider::new();
        let peer = app.agent_split.peer.as_mut().unwrap();
        peer.provider = Some(Box::new(provider));
        peer.connection = Connection::Ready;
        peer.conversations.insert(
            "a-peer".into(),
            Conversation::new(session("a-peer", &dir_a, "A peer")),
        );
        peer.selected = Some("a-peer".into());
    }

    // 模拟用户点击右侧规划面板：焦点在右，`App.agent` 是规划面板。
    app.swap_agent_panes();
    assert!(app.agent_split.focus_right);
    assert!(app.agent.as_ref().unwrap().plan_only);

    app.open_folder_now(&dir_b);

    let root = app.editor.root().map(Path::to_path_buf);
    let panel = app.agent.as_ref().unwrap();
    assert!(!app.agent_split.focus_right);
    // 主面板仍是执行面板，并打开新项目最近的会话；规划面板保持空白。
    assert!(!panel.plan_only);
    assert!(panel.auto_open_latest);
    assert_eq!(panel.workspace_root, root);
    assert!(panel.conversations.is_empty());
    let peer = app.agent_split.peer.as_ref().unwrap();
    assert!(peer.plan_only);
    assert_eq!(peer.workspace_root, root);
    assert!(peer.conversations.is_empty());
    // 副屏是独立的规划面板：重连后是空白的新对话，不与主面板打开同一条会话。
    assert!(peer.selected.is_none());
    assert!(!peer.auto_open_latest);
    assert!(peer.tab == Tab::Chat);
    // 副屏也属于新项目，不再显示「连接属于另一个项目」。
    assert!(app.agent_matches_workspace(peer));
    let _ = std::fs::remove_dir_all(dir_a);
    let _ = std::fs::remove_dir_all(dir_b);
}

#[test]
fn startup_opens_the_agent_panel_and_the_latest_conversation() {
    let dir = test_temp_dir("startup-agent-history");
    let mut app = app_in_dir(&dir);
    app.open_agent_latest_on_startup();
    let panel = app.agent.as_ref().expect("agent panel");
    assert!(panel.shown);
    assert!(panel.tab == Tab::Chat);
    assert!(panel.auto_open_latest);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn switching_projects_resets_the_agent_history_and_opens_the_latest_session() {
    let dir_a = test_temp_dir("agent-project-a");
    let dir_b = test_temp_dir("agent-project-b");
    let mut app = app_in_dir(&dir_a);
    app.toggle_agent();
    let (provider, _commands, _) = RecordingProvider::new();
    let session = |id: &str, cwd: &Path, title: &str| Session {
        id: id.into(),
        cwd: cwd.to_path_buf(),
        title: title.into(),
        model: None,
        effort: None,
    };
    {
        let panel = app.agent.as_mut().unwrap();
        panel.provider = Some(Box::new(provider));
        panel.connection = Connection::Ready;
        panel.conversations.insert(
            "a-session".into(),
            Conversation::new(session("a-session", &dir_a, "A")),
        );
        panel.selected = Some("a-session".into());
        panel
            .catalog
            .history
            .push(session("a-session", &dir_a, "A"));
    }

    app.open_folder_now(&dir_b);

    let panel = app.agent.as_ref().unwrap();
    assert_eq!(panel.workspace_root.as_deref(), app.editor.root());
    assert!(panel.conversations.is_empty());
    assert!(panel.tab == Tab::Chat);
    assert!(panel.auto_open_latest);

    // 新项目的历史到达后，自动打开最近的一条（列表由新到旧）。
    let (provider, commands, _) = RecordingProvider::new();
    {
        let panel = app.agent.as_mut().unwrap();
        panel.provider = Some(Box::new(provider));
        panel.connection = Connection::Ready;
        panel.refresh_history();
    }
    let hist_req = commands
        .borrow()
        .iter()
        .rev()
        .find_map(|(id, cmd)| matches!(cmd, Command::History(None)).then_some(*id))
        .expect("history request for the new project");
    app.agent.as_mut().unwrap().event(Event::History(
        hist_req,
        vec![
            session("b-latest", &dir_b, "Latest in B"),
            session("b-older", &dir_b, "Older in B"),
        ],
        None,
    ));
    assert!(
        commands
            .borrow()
            .iter()
            .any(|(_, cmd)| matches!(cmd, Command::Resume(id) if id == "b-latest"))
    );

    let _ = std::fs::remove_dir_all(dir_a);
    let _ = std::fs::remove_dir_all(dir_b);
}

#[test]
fn context_usage_does_not_reserve_an_empty_status_row() {
    let (mut app, turn) = test_panel(0);
    paint(&mut app);
    let plain = app.agent.as_ref().unwrap().viewport.y;

    let panel = app.agent.as_mut().unwrap();
    panel.event(Event::Tokens(turn, 98_900, 98_900, Some(1_000_000)));
    paint(&mut app);
    assert_eq!(app.agent.as_ref().unwrap().viewport.y, plain);
}

#[test]
fn context_usage_ring_sits_left_of_the_permission_picker() {
    let (mut app, turn) = test_panel(0);
    let panel = app.agent.as_mut().unwrap();
    panel.backend = Backend::Codex;
    panel.permissions = PermissionMode::Ask;
    panel.event(Event::Tokens(
        turn.clone(),
        1_000_000,
        98_900,
        Some(1_000_000),
    ));
    let (label, fraction) = panel.token_usage().expect("usage");
    assert_eq!(label, "98.9k/1.0M");
    assert!((fraction - 0.0989).abs() < 0.001);

    let permission_x = |app: &mut App| {
        paint(app);
        app.agent
            .as_ref()
            .unwrap()
            .hits
            .iter()
            .find_map(|(rect, hit)| matches!(hit, Hit::TogglePermissions).then_some(rect.x))
            .expect("permission control")
    };
    let with_usage = permission_x(&mut app);
    if std::env::var_os("WINC_SNAPSHOT_DIR").is_some() {
        crate::app::snapshot::shoot(&mut app, "agent-context-usage");
    }

    let panel = app.agent.as_mut().unwrap();
    panel.event(Event::Tokens(turn, 0, 0, None));
    assert!(panel.token_usage().is_none());
    let without_usage = permission_x(&mut app);

    assert!(
        with_usage > without_usage + 11.0,
        "permission picker should follow the usage ring: {with_usage} vs {without_usage}"
    );
}

#[test]
fn agent_composer_can_be_resized_from_its_top_edge() {
    use winit::event::MouseButton;

    let (mut app, _) = test_panel(0);
    app.agent.as_mut().unwrap().field.set_text("draft");
    paint(&mut app);
    let (resize, before) = {
        let panel = app.agent.as_ref().unwrap();
        (
            panel.composer_resize.expect("resize handle"),
            panel.composer_input_drawn,
        )
    };
    let (x, y) = (resize.x + resize.w / 2.0, resize.y + resize.h / 2.0);
    app.on_mouse_move(x, y);
    app.on_mouse_down(MouseButton::Left);
    assert!(matches!(app.pointer.drag, Drag::AgentComposer { .. }));
    app.on_mouse_move(x, y - 40.0);
    app.on_mouse_up(MouseButton::Left);
    paint(&mut app);
    let panel = app.agent.as_ref().unwrap();
    assert!(panel.composer_input_drawn >= before + 30.0);
    assert_eq!(app.state.agent_composer_height, panel.composer_input_height);
}
