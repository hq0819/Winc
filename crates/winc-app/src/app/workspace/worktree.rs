//! 文件视图中的工作区切换，以及同一窗口内各工作树的编辑现场。
//!
//! 工作区指当前 Git 仓库的一个 worktree。切换时不新开窗口，而是换入该工作树自己的编辑器、
//! 文件树界面、搜索条件和 Agent 面板；回到之前的工作树时恢复原来的标签、光标、滚动位置和
//! 会话。空闲的非活动 Agent 连接会释放，正在执行的连接继续运行并收下结果。

use std::path::{Path, PathBuf};

use winc_editor::git::Worktree;

use super::*;
use crate::app::animation::{Clock, TREE_ANIMATION};
use crate::app::diff::DiffState;
use crate::app::{Focus, Hover};
use crate::layout::SidebarView;
use crate::theme::TREE_ROW;

/// 工作区标题行的高度，与大纲标题行相同。
pub(crate) const WORKTREE_HEADER: f32 = super::outline::OUTLINE_HEADER;
/// 工作区列表每一行的高度。
pub(crate) const WORKTREE_ROW: f32 = TREE_ROW;
/// 展开后最多给列表留的高度（逻辑像素）；更多工作树在列表内滚动。
const WORKTREE_LIST_MAX: f32 = 8.0 * WORKTREE_ROW;
/// 文件树和工作区同时显示时，文件树至少保留的高度。
const WORKTREE_TREE_MIN: f32 = 3.0 * WORKTREE_ROW;

/// 文件中可点击的工作区部件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreeTarget {
    /// 标题行：展开或收起列表。
    Header,
    /// 一个工作树行，值为 [`App::worktree_items`] 的下标。
    Row(usize),
}

/// “工作区”一栏的界面状态。
pub struct WorktreeSection {
    /// 是否展开。
    pub open: bool,
    /// 展开、收起的高度过渡。
    pub motion: Option<(f32, Clock)>,
    /// 列表的滚动位置（逻辑像素）。
    pub scroll: f32,
}

impl Default for WorktreeSection {
    fn default() -> Self {
        Self {
            open: true,
            motion: None,
            scroll: 0.0,
        }
    }
}

/// 列表中显示的一个工作树。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeItem {
    /// 工作树的根目录。
    pub path: PathBuf,
    /// 列表中的名字。
    pub label: String,
    /// 签出的分支或游离提交；裸工作树没有。
    pub head: Option<String>,
    /// 是否为主工作树。
    pub main: bool,
    /// 是否为当前工作区。
    pub current: bool,
}

/// 切回工作树时恢复的轻量界面状态。
struct WorktreeUiState {
    sidebar_visible: bool,
    sidebar_view: SidebarView,
    tab_scroll: f32,
    tree_scroll: f32,
    tree_scroll_x: f32,
    diff: DiffState,
    outline: OutlineState,
    search_query: String,
    search_replace: String,
    search_include: String,
    search_exclude: String,
    search_case_sensitive: bool,
    search_whole_word: bool,
    search_regex: bool,
    search_include_ignored: bool,
    search_replace_open: bool,
    search_details_open: bool,
    search_scroll: f32,
}

/// 同一窗口内一个工作树保留的完整编辑现场。
pub(crate) struct WorktreeContext {
    editor: Editor,
    ui: WorktreeUiState,
}

impl App {
    /// 当前 Git 仓库的主工作区和全部已签出的工作树。
    ///
    /// `GitState::worktrees` 在只有一个工作树时为空，此时从当前目录补出唯一一项。失效或已经
    /// 移除的工作树不列出。不属于同一仓库的目录不会出现在结果中。
    pub(crate) fn worktree_items(&self) -> Vec<WorktreeItem> {
        let Some(current) = self.editor.root() else {
            return Vec::new();
        };
        let in_repository = self.git_enabled()
            && (self.git.shares_repository(current)
                || self.git.root.as_deref().is_some_and(|root| {
                    current.starts_with(root) || winc_editor::same_folder(root, current)
                }));
        if !in_repository {
            return Vec::new();
        }

        let listed: Vec<&Worktree> = self
            .git
            .worktrees
            .iter()
            .filter(|worktree| !worktree.prunable)
            .collect();
        if listed.is_empty() {
            let branch = (self.git.branches.iter())
                .find(|branch| !branch.remote && branch.current)
                .map(|branch| branch.name.clone());
            return vec![self.worktree_item(current, branch, true)];
        }

        let mut items: Vec<WorktreeItem> = listed
            .into_iter()
            .enumerate()
            .map(|(index, worktree)| {
                self.worktree_item(
                    &worktree.path,
                    worktree.branch().map(str::to_owned).or_else(|| {
                        worktree
                            .oid
                            .as_ref()
                            .map(|oid| oid.chars().take(7).collect())
                    }),
                    index == 0,
                )
            })
            .collect();
        if !items
            .iter()
            .any(|item| winc_editor::same_folder(&item.path, current))
        {
            items.push(self.worktree_item(current, None, false));
        }
        items
    }

    fn worktree_item(&self, path: &Path, head: Option<String>, main: bool) -> WorktreeItem {
        WorktreeItem {
            path: path.to_path_buf(),
            label: winc_editor::git::repo_name(path),
            head,
            main,
            current: self
                .editor
                .root()
                .is_some_and(|root| winc_editor::same_folder(root, path)),
        }
    }

    /// 工作区列表的可见矩形；收起时高度为 0。
    pub(crate) fn worktree_list(&self) -> Rect {
        let area = self.layout.worktrees;
        Rect::new(
            area.x,
            area.y + WORKTREE_HEADER.min(area.h),
            area.w,
            (area.h - WORKTREE_HEADER).max(0.0),
        )
    }

    /// 工作区列表的最大滚动距离。
    pub(crate) fn worktree_max_scroll(&self) -> f32 {
        let rows = self.worktree_items().len() as f32 * WORKTREE_ROW;
        (rows - self.worktree_list().h).max(0.0)
    }

    /// 工作区一栏是否有可滚动的列表。
    pub(crate) fn worktree_list_shown(&self) -> bool {
        self.worktree_list().h > 0.0
    }

    /// 在文件树和大纲之间排出工作区一栏。
    pub(in crate::app) fn place_worktrees(&mut self) {
        let rows = self.worktree_items().len();
        let l = &mut self.layout;
        l.worktrees = Rect::default();
        if self.panels.sidebar.view != SidebarView::Files || l.tree.h <= 0.0 {
            return;
        }
        if rows == 0 {
            return;
        }
        let room = (l.tree.h - WORKTREE_HEADER).max(0.0);
        let target = if self.panels.worktrees.open {
            WORKTREE_LIST_MAX.min(rows as f32 * WORKTREE_ROW)
        } else {
            0.0
        };
        let target = target.min((room - WORKTREE_TREE_MIN).max(0.0));
        let body = self
            .panels
            .worktrees
            .motion
            .map_or(target, |(from, clock)| clock.between(from, target));
        let h = (WORKTREE_HEADER + body).min(l.tree.h);
        l.worktrees = Rect::new(l.tree.x, l.tree.bottom() - h, l.tree.w, h);
        l.tree.h -= h;
    }

    /// 展开或收起工作区列表。
    pub(in crate::app) fn toggle_worktrees_section(&mut self) {
        let from = self.worktree_list().h;
        self.panels.worktrees.open = !self.panels.worktrees.open;
        self.panels.worktrees.motion = self.clock(TREE_ANIMATION).map(|clock| (from, clock));
        self.relayout();
        self.request_redraw();
    }

    /// 处理工作区标题行或某一行的点击。
    pub(in crate::app) fn press_worktree(&mut self, target: WorktreeTarget) {
        match target {
            WorktreeTarget::Header => self.toggle_worktrees_section(),
            WorktreeTarget::Row(index) => {
                let Some(item) = self.worktree_items().get(index).cloned() else {
                    return;
                };
                if !item.current {
                    self.switch_worktree(&item.path);
                }
            }
        }
    }

    /// 点击工作树后，在同一个窗口中换入它的完整现场。
    pub(in crate::app) fn switch_worktree(&mut self, target: &Path) {
        if self
            .editor
            .root()
            .is_some_and(|root| winc_editor::same_folder(root, target))
        {
            self.focus = Focus::Tree;
            return;
        }
        if !self
            .worktree_items()
            .iter()
            .any(|item| winc_editor::same_folder(&item.path, target))
        {
            return;
        }
        let Some(old_root) = self.editor.root().map(Path::to_path_buf) else {
            return;
        };

        // 文档失去焦点即自动保存；显式切换前再同步保存一次，确保换出后磁盘已是当前内容。
        let complete = !self.restoring_tabs();
        if complete {
            self.remember_session();
        }
        self.save_before_worktree_switch();
        let old_ui = self.worktree_ui_state();
        let old_agent = self.take_agent_context();
        let agent_template = old_agent.template();
        self.panels.sidebar.view = SidebarView::Files;
        self.panels.global.query.set_text("");
        self.close_all_terminal_tabs();
        self.set_terminal_open(false);
        self.disk.restoring = None;
        self.disk.loads = Default::default();
        self.caches.sticky_cache = None;
        self.caches.wraps = Arc::default();
        self.caches.compares = Default::default();
        self.caches.line_tokens = Default::default();
        self.caches.minimap_rows = Default::default();
        self.caches.max_scroll_x = None;
        self.caches.ruler_cache = None;
        self.caches.highlight_pending = false;
        self.caches.brace_cache = None;
        self.preview = Default::default();
        self.text_content_w = 0.0;
        self.preview_tab = None;
        self.startup_file = None;
        let old_editor = std::mem::take(&mut self.editor);
        if complete {
            self.worktree_contexts.insert(
                old_root.clone(),
                WorktreeContext {
                    editor: old_editor,
                    ui: old_ui,
                },
            );
        }
        self.park_agent_context(old_root, old_agent);

        let target = target.to_path_buf();
        let restored = self.worktree_contexts.remove(&target);
        match restored {
            Some(context) => {
                self.editor = context.editor;
                self.folder_opened();
                self.restore_worktree_ui(context.ui);
                self.load_active_in_background();
                let terminal = self
                    .state
                    .session_for(&target)
                    .and_then(|session| session.terminal.clone());
                self.switch_terminal(terminal.as_ref());
            }
            None => self.open_folder_now(&target),
        }
        self.restore_agent_context(&target, agent_template);
        self.check_disk();
        self.focus = Focus::Tree;
        self.relayout();
        self.request_redraw();
    }

    fn worktree_ui_state(&mut self) -> WorktreeUiState {
        WorktreeUiState {
            sidebar_visible: self.panels.sidebar.visible,
            sidebar_view: self.panels.sidebar.view,
            tab_scroll: self.tabs.scroll,
            tree_scroll: self.panels.tree.scroll,
            tree_scroll_x: self.panels.tree.scroll_x,
            diff: std::mem::take(&mut self.diff),
            outline: std::mem::take(&mut self.panels.outline),
            search_query: self.panels.global.query.text().to_owned(),
            search_replace: self.panels.global.replace.text().to_owned(),
            search_include: self.panels.global.include.text().to_owned(),
            search_exclude: self.panels.global.exclude.text().to_owned(),
            search_case_sensitive: self.panels.global.case_sensitive,
            search_whole_word: self.panels.global.whole_word,
            search_regex: self.panels.global.regex,
            search_include_ignored: self.panels.global.include_ignored,
            search_replace_open: self.panels.global.replace_open,
            search_details_open: self.panels.global.details_open,
            search_scroll: self.panels.global.scroll,
        }
    }

    fn restore_worktree_ui(&mut self, ui: WorktreeUiState) {
        self.panels.sidebar.visible = ui.sidebar_visible;
        self.panels.sidebar.view = ui.sidebar_view;
        self.tabs.scroll = ui.tab_scroll;
        self.panels.tree.scroll = ui.tree_scroll;
        self.panels.tree.scroll_x = ui.tree_scroll_x;
        self.diff = ui.diff;
        self.panels.outline = ui.outline;
        self.panels.global.query.set_text(&ui.search_query);
        self.panels.global.replace.set_text(&ui.search_replace);
        self.panels.global.include.set_text(&ui.search_include);
        self.panels.global.exclude.set_text(&ui.search_exclude);
        self.panels.global.case_sensitive = ui.search_case_sensitive;
        self.panels.global.whole_word = ui.search_whole_word;
        self.panels.global.regex = ui.search_regex;
        self.panels.global.include_ignored = ui.search_include_ignored;
        self.panels.global.replace_open = ui.search_replace_open;
        self.panels.global.details_open = ui.search_details_open;
        self.panels.global.scroll = ui.search_scroll;
        if ui.sidebar_view == SidebarView::Search && !ui.search_query.is_empty() {
            self.run_global_search();
        }
    }

    /// 工作区列表中一行的悬停目标。
    pub(crate) fn worktree_hover(&self, x: f32, y: f32) -> Option<Hover> {
        crate::layout::hit(&self.hits.worktrees, x, y)
            .map(Hover::Worktree)
            .or_else(|| self.layout.worktrees.contains(x, y).then_some(Hover::None))
    }
}
