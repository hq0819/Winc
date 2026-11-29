//! 文件树和大纲之间的“工作区”切换：标题、可滚动的 worktree 列表、当前项与分支。

use std::f32::consts::FRAC_PI_2;

use winc_i18n::t;

use super::*;
use crate::app::{Hover, WORKTREE_HEADER, WORKTREE_ROW, WorktreeTarget};

/// 箭头中心离标题行底色左边的距离。
const ARROW: f32 = 10.0;
/// 标题文字离底色左边的距离。
const TITLE: f32 = ARROW + 10.0;
/// 工作树图标中心离列表左边的距离。
const ICON: f32 = 20.0;
/// 工作树名字离列表左边的距离。
const NAME: f32 = 38.0;
/// 分支文字离名字末尾的距离。
const BRANCH_TEXT: f32 = 22.0;
/// 分支文字至少需要的宽度；不足时只显示名字。
const BRANCH_MIN: f32 = 32.0;

/// 绘制工作区一栏：标题行始终在列表上方，展开时向上占据文件树空间。
pub(in crate::view) fn draw_worktrees(app: &mut App, frame: &mut Frame<'_>) {
    let section = app.layout.worktrees;
    if section.h <= 0.0 {
        return;
    }
    let p = &*app.palette;
    let clip = app.layout.sidebar.intersect(section);
    frame.surface_clipped(section, 0.0, p.sidebar_bg, clip);
    frame.rect_clipped(
        Rect::new(section.x, section.y, section.w, 1.0),
        0.0,
        p.separator,
        clip,
    );

    let header = Rect::new(
        section.x,
        section.y,
        section.w,
        WORKTREE_HEADER.min(section.h),
    );
    let band = Rect::new(
        header.x + 8.0,
        header.y + 1.0,
        (header.w - 16.0).max(0.0),
        (header.h - 1.0).max(0.0),
    );
    let mut hits = Vec::new();
    let hovered = app.pointer.hover == Hover::Worktree(WorktreeTarget::Header);
    if hovered {
        frame.rect_clipped(band, RADIUS_ROW, p.hover, clip);
    }
    let cy = band.y + band.h / 2.0;
    let share = app.panels.worktrees.motion.map_or(
        f32::from(u8::from(app.panels.worktrees.open)),
        |(_, clock)| {
            if app.panels.worktrees.open {
                clock.progress()
            } else {
                1.0 - clock.progress()
            }
        },
    );
    icons::chevron_turned(
        frame,
        (band.x + ARROW, cy),
        6.0,
        share * FRAC_PI_2,
        p.text_dim,
        clip,
    );
    label(
        frame,
        app,
        app.fonts.ui_small,
        (band.x + TITLE, band),
        t!("workspace-worktrees-title"),
        p.text_muted,
        clip,
    );
    hits.push((band, WorktreeTarget::Header));

    let list = app.worktree_list();
    if list.h > 0.0 {
        let items = app.worktree_items();
        let content = items.len() as f32 * WORKTREE_ROW;
        let scroll = app
            .panels
            .worktrees
            .scroll
            .clamp(0.0, (content - list.h).max(0.0));
        app.panels.worktrees.scroll = scroll;
        let first = (scroll / WORKTREE_ROW).floor() as usize;
        let rows = (list.h / WORKTREE_ROW).ceil() as usize + 1;
        for (index, item) in items.iter().enumerate().skip(first).take(rows) {
            let y = list.y + index as f32 * WORKTREE_ROW - drawn_scroll(scroll);
            let row = Rect::new(list.x, y, list.w, WORKTREE_ROW);
            let pill = Rect::new(
                row.x + 8.0,
                row.y + 1.0,
                (row.w - 16.0).max(0.0),
                row.h - 2.0,
            );
            let hovered = app.pointer.hover == Hover::Worktree(WorktreeTarget::Row(index));
            if item.current {
                frame.rect_clipped(pill, RADIUS_ROW, p.selection, clip);
            } else if hovered {
                frame.rect_clipped(pill, RADIUS_ROW, p.hover, clip);
            }
            let cy = row.y + row.h / 2.0;
            let color = if item.current { p.accent } else { p.text_muted };
            icons::worktree_small(frame, (row.x + ICON, cy), color, clip);

            let right = row.right() - 12.0;
            let suffix = (item.main || item.current).then(|| {
                if item.current {
                    t!("git-commit-repository-current")
                } else {
                    t!("agent-worktree-main")
                }
            });
            let suffix_width = suffix.map_or(0.0, |text| {
                frame.measure(Font::ui(app.fonts.ui_small), text) + 8.0
            });
            let suffix_x = right - suffix_width;
            let mut text_right = if suffix_width > 0.0 {
                suffix_x - 4.0
            } else {
                right
            };
            let branch_x = row.x + NAME + 96.0;
            if let Some(head) = &item.head
                && text_right - branch_x >= BRANCH_MIN
            {
                let head = ellipsize(frame, head, app.fonts.ui_small, text_right - branch_x);
                icons::branch_small(frame, (branch_x - 8.0, cy), p.text_dim, clip);
                label(
                    frame,
                    app,
                    app.fonts.ui_small,
                    (branch_x, row),
                    &head,
                    p.text_dim,
                    clip,
                );
                text_right = branch_x - BRANCH_TEXT;
            }
            let label_x = row.x + NAME;
            let name = ellipsize(
                frame,
                &item.label,
                app.fonts.ui,
                (text_right - label_x).max(0.0),
            );
            ui_text(
                frame,
                app,
                label_x,
                row,
                &name,
                if item.current { p.text } else { p.text_muted },
                clip,
            );
            if let Some(suffix) = suffix
                && suffix_x >= label_x + 40.0
            {
                label(
                    frame,
                    app,
                    app.fonts.ui_small,
                    (suffix_x, row),
                    suffix,
                    if item.current { p.accent } else { p.text_dim },
                    clip,
                );
            }
            if y + WORKTREE_ROW > list.y && y < list.bottom() {
                hits.push((row.intersect(list), WorktreeTarget::Row(index)));
            }
        }
        draw_scrollbar(app, frame, ScrollArea::Worktrees, 0, list, scroll, content);
    }
    app.hits.worktrees = hits;
}
