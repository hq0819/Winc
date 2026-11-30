use std::borrow::Cow;

use super::*;
use crate::winc::{ProjectWindow, Request, WindowKey};

pub(crate) const PROJECT_HEADER: f32 = 24.0;
pub(crate) const PROJECT_ROW: f32 = 24.0;
pub(crate) const PROJECT_SHORTCUTS: usize = 9;

/// 第 `index` 个项目在列表中显示的名字。
///
/// 与另一个打开的项目同名时，后面接上文件夹名；文件夹名也相同时接完整路径，避免两行看起来
/// 一样却指向不同窗口。
pub(crate) fn project_label(projects: &[ProjectWindow], index: usize) -> Cow<'_, str> {
    let Some(project) = projects.get(index) else {
        return Cow::Borrowed("");
    };
    if !projects
        .iter()
        .any(|other| other.key != project.key && other.name == project.name)
    {
        return Cow::Borrowed(project.name.as_str());
    }
    let folder = winc_editor::display_name(&project.root);
    let suffix = if folder == project.name {
        Cow::Owned(winc_editor::display_path(&project.root, None))
    } else {
        folder
    };
    Cow::Owned(format!("{} · {suffix}", project.name))
}

impl App {
    pub(in crate::app) fn place_project_windows(&mut self) {
        let count = self.link.shared.projects.borrow().len();
        self.layout.project_windows = Rect::default();
        if count == 0 || self.panels.sidebar.view != SidebarView::Files {
            self.panels.sidebar.project_scroll = 0.0;
            return;
        }
        let tree = &mut self.layout.tree;
        let rows = (((tree.h - PROJECT_HEADER) / (2.0 * PROJECT_ROW))
            .floor()
            .max(0.0) as usize)
            .min(count)
            .min(PROJECT_SHORTCUTS);
        if rows == 0 || tree.w <= 0.0 {
            return;
        }
        let height = PROJECT_HEADER + rows as f32 * PROJECT_ROW;
        tree.h -= height;
        self.layout.project_windows = Rect::new(tree.x, tree.bottom(), tree.w, height);
        let max = (count - rows) as f32 * PROJECT_ROW;
        self.panels.sidebar.project_scroll = self.panels.sidebar.project_scroll.min(max);
    }

    pub(crate) fn project_window_list(&self) -> Rect {
        let area = self.layout.project_windows;
        Rect::new(
            area.x,
            area.y + PROJECT_HEADER,
            area.w,
            (area.h - PROJECT_HEADER).max(0.0),
        )
    }

    pub(in crate::app) fn project_window_at(&self, x: f32, y: f32) -> Option<WindowKey> {
        let list = self.project_window_list();
        if !list.contains(x, y) {
            return None;
        }
        let index = ((y - list.y + self.panels.sidebar.project_scroll) / PROJECT_ROW) as usize;
        self.link
            .shared
            .projects
            .borrow()
            .get(index)
            .map(|project| project.key)
    }

    pub(in crate::app) fn focus_project_window(&self, key: WindowKey) {
        self.link.shared.request(Request::Focus(key));
    }

    pub(in crate::app) fn scroll_project_windows(&mut self, delta: f32) {
        let count = self.link.shared.projects.borrow().len();
        let max = (count as f32 * PROJECT_ROW - self.project_window_list().h).max(0.0);
        let scroll = &mut self.panels.sidebar.project_scroll;
        *scroll = (*scroll + delta).clamp(0.0, max);
    }

    fn project_window_shortcut(&self, index: usize) -> bool {
        let projects = self.link.shared.projects.borrow();
        if let Some(project) = projects.get(index) {
            self.focus_project_window(project.key);
            return true;
        }
        false
    }

    pub(in crate::app) fn project_window_key(&self, key: &str) -> bool {
        let modifiers = self.pointer.modifiers;
        if !cfg!(target_os = "macos")
            || !modifiers.super_key()
            || modifiers.alt_key()
            || modifiers.control_key()
            || self
                .pending_chord
                .is_some_and(|chord| chord.holds(self.focus))
        {
            return false;
        }
        match key.as_bytes() {
            b"`" | b"~" => self.cycle_project_windows(),
            [digit @ b'1'..=b'9'] if !modifiers.shift_key() => {
                self.project_window_shortcut(usize::from(*digit - b'1'))
            }
            _ => false,
        }
    }

    pub(in crate::app) fn cycle_project_windows(&self) -> bool {
        if !self
            .link
            .shared
            .projects
            .borrow()
            .iter()
            .any(|project| Some(project.key) != self.link.key)
        {
            return false;
        }
        self.link.shared.request(Request::CycleProjectWindows);
        true
    }
}
