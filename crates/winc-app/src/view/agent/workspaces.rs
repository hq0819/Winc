//! Horizontal worktree tabs at the top of the Agent panel.

use super::*;
use crate::app::agent::{Hit, WorktreeAgentState};

const TAB_GAP: f32 = 4.0;
const TAB_PAD: f32 = 8.0;
const STATUS_W: f32 = 20.0;

/// Draws one stable, non-closable tab per worktree. The icon summarizes the
/// parked Agent state, while the active tab is distinguished by both a fill
/// and an accent underline.
pub(super) fn draw_workspace_tabs(app: &App, frame: &mut Frame<'_>, panel: &mut Panel, area: Rect) {
    let items = app.worktree_items();
    if items.is_empty() || area.w <= 24.0 || area.h <= 0.0 {
        return;
    }

    let p = &*app.palette;
    let gaps = TAB_GAP * items.len().saturating_sub(1) as f32;
    let equal = ((area.w - gaps) / items.len() as f32).max(0.0);
    let mut x = area.x;
    let (mx, my) = app.mouse();
    let hover_enabled = app.cursor_inside();

    for item in items {
        let label = if item.main {
            item.label.as_str()
        } else {
            item.head.as_deref().unwrap_or(&item.label)
        };
        let desired = (frame.measure_compat(AgentFont::Ui, app.fonts.ui_small, label)
            + STATUS_W
            + 2.0 * TAB_PAD
            + 4.0)
            .clamp(56.0, 176.0);
        let width = desired.min(equal).min(area.right() - x);
        if width < 28.0 {
            break;
        }
        let tab = Rect::new(
            x,
            area.y + (area.h - BUTTON_SMALL).max(0.0) / 2.0,
            width,
            BUTTON_SMALL.min(area.h),
        );
        let hovered = hover_enabled && tab.contains(mx, my);
        workspace::top_bar::draw_tab_fill(frame, p, tab, item.current, hovered, area);
        if item.current {
            frame.rect_clipped(
                Rect::new(
                    tab.x + TAB_PAD,
                    tab.bottom() - 2.0,
                    (tab.w - 2.0 * TAB_PAD).max(0.0),
                    2.0,
                ),
                1.0,
                p.accent,
                area,
            );
        }

        let (cx, cy) = (tab.x + TAB_PAD + 5.0, center(tab).1);
        draw_state(app, frame, item.agent_state, (cx, cy), tab);
        let text = Rect::new(
            tab.x + STATUS_W + TAB_PAD,
            tab.y,
            (tab.right() - tab.x - STATUS_W - TAB_PAD - 2.0).max(0.0),
            tab.h,
        );
        let label = ellipsize(frame, label, app.fonts.ui_small, text.w);
        let color = if item.current || hovered {
            p.text
        } else {
            p.text_muted
        };
        ui_text_small(frame, app, text.x, text, &label, color, area);
        if width > 28.0 {
            panel.hits.push((
                tab,
                Hit::SelectWorktree((!item.current).then_some(item.path)),
            ));
        }
        x = tab.right() + TAB_GAP;
    }
}

fn draw_state(
    app: &App,
    frame: &mut Frame<'_>,
    state: WorktreeAgentState,
    center: (f32, f32),
    clip: Rect,
) {
    let p = &*app.palette;
    match state {
        WorktreeAgentState::Idle => {
            frame.rect_clipped_compat(
                Rect::new(center.0 - 2.5, center.1 - 2.5, 5.0, 5.0),
                p.text_dim,
                2.5,
                clip,
            );
        }
        WorktreeAgentState::Running => {
            icons::spinner(frame, center, 4.5, icons::spin_turn() * 0.5, p.accent, clip);
        }
        WorktreeAgentState::Waiting => icons::warning(frame, center, p.warning, clip),
        WorktreeAgentState::Completed => icons::done(frame, center, p.accent, clip),
        WorktreeAgentState::Failed => icons::error(frame, center, p.error, clip),
    }
}
