//! Approval and elicitation interactions inside the Agent transcript area.

use super::*;

/// 审批、提问这类交互不占满聊天区：限制最大宽度并在聊天区里居中。
const INTERACTION_MAX_WIDTH: f32 = 560.0;
/// 交互左右留白（逻辑像素）。
const INTERACTION_INSET: f32 = 12.0;
/// 审批卡片内上下留白（逻辑像素）。
pub(super) const APPROVAL_PAD_Y: f32 = 8.0;
/// 详情卡片内的留白（逻辑像素）。
const DETAIL_PAD_X: f32 = 10.0;
const DETAIL_PAD_Y: f32 = 8.0;
/// 详情文字与右侧滚动条之间留出的宽度（逻辑像素）。
const DETAIL_SCROLL_GAP: f32 = 8.0;

/// 返回审批卡片在聊天区底部占用的总高度（含上下留白），最多占聊天区的一半。
pub(super) fn approval_height(app: &App, frame: &mut Frame<'_>, panel: &Panel, area: Rect) -> f32 {
    let Some(approval) = panel.approval() else {
        return 0.0;
    };
    let width = ((area.w - 2.0 * INTERACTION_INSET).min(INTERACTION_MAX_WIDTH)).max(4.0);
    let text_w = (width - 2.0 * DETAIL_PAD_X - DETAIL_SCROLL_GAP).max(4.0);
    let lines = wrap_lines(frame, app, &approval.details, text_w, AgentFont::Ui);
    let details_h = lines.len() as f32 * ROW + 2.0 * DETAIL_PAD_Y;
    let content =
        TAB_HEIGHT + SIDEBAR_LIST_GAP + details_h + 2.0 * SIDEBAR_LIST_GAP + 1.0 + BUTTON_SMALL;
    let min =
        (2.0 * APPROVAL_PAD_Y + TAB_HEIGHT + BUTTON_SMALL + 3.0 * SIDEBAR_LIST_GAP).min(area.h);
    (content + 2.0 * APPROVAL_PAD_Y).min(area.h * 0.5).max(min)
}

pub(super) fn draw_approval(app: &App, frame: &mut Frame<'_>, panel: &mut Panel, area: Rect) {
    let Some(approval) = panel.approval() else {
        return;
    };
    let (id, kind, reviewable) = (approval.id, approval.kind, approval.reviewable);
    // 刚点过复制时，复制按钮短暂显示「✓ 已复制」，按钮相应加宽一点。
    let copied = panel
        .copied_target(std::time::Instant::now())
        .is_some_and(|target| matches!(target, CopiedTarget::Approval));
    let decisions = approval.decisions.clone();
    let p = &*app.palette;
    // 与提问一致：限制宽度并居中；详情、分隔线和决定按钮按阅读顺序排在可滚动的内容里。
    let width = ((area.w - 2.0 * INTERACTION_INSET).min(INTERACTION_MAX_WIDTH)).max(4.0);
    let x = area.x + (area.w - width) * 0.5;
    let head = Rect::new(x, area.y, width, TAB_HEIGHT);
    let copy_label = if copied {
        format!("✓  {}", t!("agent-copied"))
    } else {
        t!("agent-copy").to_owned()
    };
    let copy_w = if copied { 78.0 } else { 65.0 };
    let copy = Rect::new(
        head.right() - copy_w,
        head.y + (head.h - BUTTON_SMALL) / 2.0,
        copy_w,
        BUTTON_SMALL,
    );
    let top = head.bottom() + SIDEBAR_LIST_GAP;
    let viewport = Rect::new(x, top, width, (area.bottom() - top).max(0.0));
    let text_w = (viewport.w - 2.0 * DETAIL_PAD_X - DETAIL_SCROLL_GAP).max(4.0);
    let lines = wrap_lines(frame, app, &approval.details, text_w, AgentFont::Ui);
    let title = match kind {
        ApprovalKind::Command => t!("agent-approve-command"),
        ApprovalKind::Files => t!("agent-approve-files"),
        ApprovalKind::Permissions => t!("agent-approve-permissions"),
    };
    let title_area = Rect::new(head.x, head.y, (copy.x - 8.0 - head.x).max(0.0), head.h);
    ui_text(
        frame,
        app,
        title_area.x,
        title_area,
        title,
        p.warning,
        title_area,
    );
    // 详情放在圆角卡片里：第一行（工具/命令）用正文色，其余说明用次要文字色。
    let details_h = lines.len() as f32 * ROW + 2.0 * DETAIL_PAD_Y;
    let details_card = Rect::new(
        viewport.x,
        viewport.y - panel.approval_scroll,
        viewport.w,
        details_h,
    );
    let separator_y = details_card.bottom() + SIDEBAR_LIST_GAP;
    let action_y = separator_y + 1.0 + SIDEBAR_LIST_GAP;
    let content_h = details_h + 2.0 * SIDEBAR_LIST_GAP + 1.0 + BUTTON_SMALL;
    panel.approval_viewport = viewport;
    panel.approval_max_scroll = (content_h - viewport.h).max(0.0);
    panel.approval_scroll = panel.approval_scroll.min(panel.approval_max_scroll);
    let separator_visible = separator_y >= viewport.y && separator_y < viewport.bottom();
    let action_visible = action_y >= viewport.y && action_y + BUTTON_SMALL <= viewport.bottom();
    {
        let mut actions = Actions {
            app,
            frame,
            hits: &mut panel.hits,
        };
        // 「复制」与滚动提示在标题行右侧。
        if panel.approval_max_scroll > 0.0 {
            let max_w = (copy.x - 8.0 - head.x).max(0.0);
            if max_w > 0.0 {
                let hint = t!("agent-approval-details");
                let text = ellipsize(actions.frame, &hint, app.fonts.ui_small, max_w);
                let w = actions
                    .frame
                    .measure_compat(AgentFont::Ui, app.fonts.ui_small, &text);
                let row = Rect::new(copy.x - 8.0 - w, copy.y, w, copy.h);
                ui_text_small(
                    actions.frame,
                    app,
                    row.x,
                    row,
                    &text,
                    app.palette.text_muted,
                    row,
                );
            }
        }
        actions.button(copy, &copy_label, Hit::CopyApproval, copied, true);

        // 决定按钮与提问一样排在内容下方、右对齐。
        if action_visible {
            let entries: Vec<(String, Hit, bool, bool)> = (decisions.iter())
                .map(|&decision| {
                    let (label, grant) = match decision {
                        ApprovalDecision::Accept => (t!("agent-approve"), true),
                        ApprovalDecision::AcceptForSession => (t!("agent-approve-session"), true),
                        ApprovalDecision::Decline => (t!("agent-deny"), false),
                        ApprovalDecision::Cancel => (t!("agent-cancel-turn"), false),
                    };
                    (
                        label.to_owned(),
                        Hit::Decide(id, decision),
                        decision == ApprovalDecision::Accept,
                        !grant || reviewable,
                    )
                })
                .collect();
            let widths: Vec<f32> = (entries.iter())
                .map(|(label, ..)| button_width(app, actions.frame, label).clamp(64.0, 110.0))
                .collect();
            let total =
                widths.iter().sum::<f32>() + BUTTON_GAP * entries.len().saturating_sub(1) as f32;
            let mut button_x = (x + width - total).max(x);
            for ((label, hit, emphasized, enabled), button_w) in entries.into_iter().zip(widths) {
                let button = Rect::new(button_x, action_y, button_w, BUTTON_SMALL);
                actions.button(button, &label, hit, emphasized, enabled);
                button_x += button_w + BUTTON_GAP;
            }
        }
    }
    if separator_visible {
        let separator = Rect::new(x, separator_y, width, 1.0);
        frame.rect_clipped(separator, 0.0, p.border.alpha(0.5), viewport);
    }
    surface(
        frame,
        details_card,
        p.group_bg,
        p.border,
        RADIUS_ROW + 2.0,
        viewport,
    );
    for (index, line) in lines.iter().enumerate() {
        let y = details_card.y + DETAIL_PAD_Y + index as f32 * ROW;
        let row = Rect::new(details_card.x + DETAIL_PAD_X, y, text_w, ROW);
        if row.bottom() <= viewport.y || row.y >= viewport.bottom() {
            continue;
        }
        let clip = row.intersect(viewport);
        if index == 0 {
            ui_text(frame, app, row.x, row, &line.text, p.text, clip);
        } else {
            ui_text_small(frame, app, row.x, row, &line.text, p.text_muted, clip);
        }
    }
    if panel.approval_max_scroll > 0.0 {
        let opacity = panel.scrollbar_opacity(app.animations_on());
        if opacity > 0.005 {
            let thumb = (viewport.h * viewport.h / content_h)
                .max(18.0)
                .min(viewport.h);
            let fraction = if panel.approval_max_scroll > 0.0 {
                (panel.approval_scroll / panel.approval_max_scroll).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let thumb_y = viewport.y + (viewport.h - thumb) * fraction;
            frame.rect_clipped_compat(
                Rect::new(viewport.right() - 4.0, thumb_y, 3.0, thumb),
                p.border.alpha(p.border.a * opacity),
                2.0,
                viewport,
            );
        }
    } else {
        panel.hide_scrollbar();
    }
}

pub(super) fn draw_elicitation(
    app: &mut App,
    frame: &mut Frame<'_>,
    panel: &mut Panel,
    area: Rect,
) {
    let Some(can_submit) = panel.elicitation().map(|draft| draft.can_submit()) else {
        return;
    };
    let p = app.palette.clone();
    // 提问不占满聊天区：限制最大宽度并居中，左右留出空白。
    let width = ((area.w - 2.0 * INTERACTION_INSET).min(INTERACTION_MAX_WIDTH)).max(4.0);
    let x = area.x + (area.w - width) * 0.5;
    let head = Rect::new(x, area.y, width, TAB_HEIGHT);
    let top = head.bottom() + SIDEBAR_LIST_GAP;
    let viewport = Rect::new(area.x, top, area.w, (area.bottom() - top).max(0.0));
    ui_text(
        frame,
        app,
        head.x,
        head,
        t!("agent-question-title"),
        p.accent,
        head,
    );
    panel.viewport = viewport;
    if viewport.h <= 0.0 || viewport.w <= 0.0 {
        panel.max_scroll = 0.0;
        return;
    }

    // 选项和输入框在问题标题下再缩进一级，形成层次。
    let option_x = x + 8.0;
    let option_w = (width - 16.0).max(4.0);
    let mut hits = std::mem::take(&mut panel.hits);
    let scroll = panel.scroll;
    let (mx, my) = app.mouse();
    let app_focused = app.focus == Focus::Agent;
    let mut ime_cursor = None;

    let mut y = viewport.y - scroll;
    let start_y = y;

    if let Some(draft) = panel.elicitation_mut() {
        let message = draft.request.message.trim();
        let show_message = !message.is_empty()
            && !(draft.request.fields.len() == 1
                && draft.request.fields[0].title.trim() == message);
        if show_message {
            for line in wrap_text(message, width, |text| {
                frame.measure_compat(AgentFont::Ui, app.fonts.ui_small, text)
            }) {
                let row = Rect::new(x, y, width, ROW);
                if row.bottom() > viewport.y && row.y < viewport.bottom() {
                    ui_text_small(
                        frame,
                        app,
                        row.x,
                        row,
                        line,
                        p.text_muted,
                        row.intersect(viewport),
                    );
                }
                y += ROW;
            }
            y += SIDEBAR_LIST_GAP;
        }

        let field_count = draft.request.fields.len();
        // 只有带选项的字段算一道“问题”；同一题后的 Other/补充输入不编号、不加分隔线。
        let question_total = (draft.request.fields.iter())
            .filter(|field| {
                matches!(
                    &field.kind,
                    ElicitationFieldKind::SingleSelect(_)
                        | ElicitationFieldKind::MultiSelect(_)
                        | ElicitationFieldKind::Boolean
                )
            })
            .count();
        let mut question_no = 0;
        for field_index in 0..field_count {
            let numbered = matches!(
                &draft.request.fields[field_index].kind,
                ElicitationFieldKind::SingleSelect(_)
                    | ElicitationFieldKind::MultiSelect(_)
                    | ElicitationFieldKind::Boolean
            );
            if numbered {
                question_no += 1;
                if question_no > 1 {
                    y += SIDEBAR_GAP;
                    let separator = Rect::new(x, y, width, 1.0);
                    if separator.y >= viewport.y && separator.y < viewport.bottom() {
                        frame.rect_clipped(separator, 0.0, p.border.alpha(0.55), viewport);
                    }
                    y += SIDEBAR_GAP;
                }
            }
            let title = if draft.request.fields[field_index].required {
                format!("{} *", draft.request.fields[field_index].title)
            } else {
                draft.request.fields[field_index].title.clone()
            };
            let title = if numbered && question_total > 1 {
                format!("{question_no}. {title}")
            } else {
                title
            };
            let description = draft.request.fields[field_index].description.clone();
            let is_text = matches!(
                draft.request.fields[field_index].kind,
                ElicitationFieldKind::Text | ElicitationFieldKind::Number { .. }
            );
            for line in wrap_text(&title, width, |text| {
                frame.measure_compat(AgentFont::Ui, app.fonts.ui, text)
            }) {
                let row = Rect::new(x, y, width, ROW);
                if row.bottom() > viewport.y && row.y < viewport.bottom() {
                    ui_text(
                        frame,
                        app,
                        row.x,
                        row,
                        line,
                        p.text,
                        row.intersect(viewport),
                    );
                }
                y += ROW;
            }
            if !description.is_empty() && !is_text {
                for line in wrap_text(&description, width, |text| {
                    frame.measure_compat(AgentFont::Ui, app.fonts.ui_small, text)
                }) {
                    let row = Rect::new(x, y, width, ROW - 2.0);
                    if row.bottom() > viewport.y && row.y < viewport.bottom() {
                        ui_text_small(
                            frame,
                            app,
                            row.x,
                            row,
                            line,
                            p.text_muted,
                            row.intersect(viewport),
                        );
                    }
                    y += ROW - 2.0;
                }
            }
            y += SIDEBAR_LIST_GAP;

            match draft.request.fields[field_index].kind.clone() {
                ElicitationFieldKind::SingleSelect(options) => {
                    for option in &options {
                        let selected =
                            draft.single[field_index].as_deref() == Some(option.value.as_str());
                        let text_w = (option_w - 34.0).max(4.0);
                        let label_lines: Vec<String> = wrap_text(&option.label, text_w, |t| {
                            frame.measure_compat(AgentFont::Ui, app.fonts.ui, t)
                        })
                        .into_iter()
                        .map(str::to_owned)
                        .collect();
                        let desc_lines: Vec<String> = if option.description.is_empty() {
                            Vec::new()
                        } else {
                            wrap_text(&option.description, text_w, |t| {
                                frame.measure_compat(AgentFont::Ui, app.fonts.ui_small, t)
                            })
                            .into_iter()
                            .map(str::to_owned)
                            .collect()
                        };
                        let h = (label_lines.len().max(1) as f32 * ROW
                            + desc_lines.len() as f32 * (ROW - 2.0)
                            + 10.0)
                            .max(TREE_ROW + 4.0);
                        let card = Rect::new(option_x, y, option_w, h);
                        let hit = card.intersect(viewport);
                        if hit.h > 0.0 && hit.w > 0.0 {
                            let hovered = app.cursor_inside() && hit.contains(mx, my);
                            let fill = if selected {
                                p.selected
                            } else if hovered {
                                p.hover
                            } else {
                                p.group_bg
                            };
                            let edge = if selected { p.accent } else { p.border };
                            surface(frame, card, fill, edge, RADIUS_ROW + 2.0, viewport);
                            let dot_y = card.y + 5.0 + ROW * 0.5;
                            let outer = Rect::new(card.x + 10.0, dot_y - 5.0, 10.0, 10.0);
                            frame.rect_clipped_compat(
                                outer,
                                if selected { p.accent } else { p.border },
                                5.0,
                                viewport,
                            );
                            frame.rect_clipped_compat(
                                outer.inset(1.5, 1.5),
                                if selected { p.accent } else { fill },
                                3.5,
                                viewport,
                            );
                            if selected {
                                frame.rect_clipped_compat(
                                    outer.inset(3.0, 3.0),
                                    p.editor_bg,
                                    2.0,
                                    viewport,
                                );
                            }
                            let mut ty = card.y + 5.0;
                            for line in &label_lines {
                                let r = Rect::new(card.x + 26.0, ty, text_w, ROW);
                                ui_text(frame, app, r.x, r, line, p.text, hit);
                                ty += ROW;
                            }
                            for line in &desc_lines {
                                let r = Rect::new(card.x + 26.0, ty, text_w, ROW - 2.0);
                                ui_text_small(frame, app, r.x, r, line, p.text_muted, hit);
                                ty += ROW - 2.0;
                            }
                            hits.push((hit, Hit::ElicitSelect(field_index, option.value.clone())));
                        }
                        y += h + SIDEBAR_LIST_GAP;
                    }
                }
                ElicitationFieldKind::MultiSelect(options) => {
                    for option in &options {
                        let selected = draft.multi[field_index].iter().any(|v| v == &option.value);
                        let text_w = (option_w - 34.0).max(4.0);
                        let label_lines: Vec<String> = wrap_text(&option.label, text_w, |t| {
                            frame.measure_compat(AgentFont::Ui, app.fonts.ui, t)
                        })
                        .into_iter()
                        .map(str::to_owned)
                        .collect();
                        let desc_lines: Vec<String> = if option.description.is_empty() {
                            Vec::new()
                        } else {
                            wrap_text(&option.description, text_w, |t| {
                                frame.measure_compat(AgentFont::Ui, app.fonts.ui_small, t)
                            })
                            .into_iter()
                            .map(str::to_owned)
                            .collect()
                        };
                        let h = (label_lines.len().max(1) as f32 * ROW
                            + desc_lines.len() as f32 * (ROW - 2.0)
                            + 10.0)
                            .max(TREE_ROW + 4.0);
                        let card = Rect::new(option_x, y, option_w, h);
                        let hit = card.intersect(viewport);
                        if hit.h > 0.0 && hit.w > 0.0 {
                            let hovered = app.cursor_inside() && hit.contains(mx, my);
                            let fill = if selected {
                                p.selected
                            } else if hovered {
                                p.hover
                            } else {
                                p.group_bg
                            };
                            let edge = if selected { p.accent } else { p.border };
                            surface(frame, card, fill, edge, RADIUS_ROW + 2.0, viewport);
                            let box_y = card.y + 5.0 + ROW * 0.5 - 5.5;
                            let check = Rect::new(card.x + 10.0, box_y, 11.0, 11.0);
                            surface(
                                frame,
                                check,
                                if selected { p.accent } else { fill },
                                if selected { p.accent } else { p.border },
                                2.5,
                                viewport,
                            );
                            if selected {
                                ui_text_small(
                                    frame,
                                    app,
                                    check.x + 1.5,
                                    check,
                                    "✓",
                                    p.editor_bg,
                                    hit,
                                );
                            }
                            let mut ty = card.y + 5.0;
                            for line in &label_lines {
                                let r = Rect::new(card.x + 26.0, ty, text_w, ROW);
                                ui_text(frame, app, r.x, r, line, p.text, hit);
                                ty += ROW;
                            }
                            for line in &desc_lines {
                                let r = Rect::new(card.x + 26.0, ty, text_w, ROW - 2.0);
                                ui_text_small(frame, app, r.x, r, line, p.text_muted, hit);
                                ty += ROW - 2.0;
                            }
                            hits.push((hit, Hit::ElicitToggle(field_index, option.value.clone())));
                        }
                        y += h + SIDEBAR_LIST_GAP;
                    }
                }
                ElicitationFieldKind::Boolean => {
                    let selected = draft.bools[field_index];
                    let card = Rect::new(option_x, y, option_w, TREE_ROW + 6.0);
                    let hit = card.intersect(viewport);
                    if hit.h > 0.0 && hit.w > 0.0 {
                        let hovered = app.cursor_inside() && hit.contains(mx, my);
                        let fill = if selected {
                            p.selected
                        } else if hovered {
                            p.hover
                        } else {
                            p.group_bg
                        };
                        let edge = if selected { p.accent } else { p.border };
                        surface(frame, card, fill, edge, RADIUS_ROW + 2.0, viewport);
                        let label = if selected {
                            format!("✓  {}", t!("agent-question-yes"))
                        } else {
                            t!("agent-question-no").to_owned()
                        };
                        ui_text(frame, app, card.x + 10.0, card, &label, p.text, hit);
                        hits.push((hit, Hit::ElicitBool(field_index)));
                    }
                    y += card.h + SIDEBAR_LIST_GAP;
                }
                ElicitationFieldKind::Text | ElicitationFieldKind::Number { .. } => {
                    let box_rect = Rect::new(option_x, y, option_w, TREE_ROW + 8.0);
                    let hit = box_rect.intersect(viewport);
                    let field_focused = app_focused && draft.focused_field == Some(field_index);
                    if hit.h > 0.0 && hit.w > 0.0 {
                        surface(
                            frame,
                            box_rect,
                            p.group_bg,
                            if field_focused {
                                p.accent.alpha(0.75)
                            } else {
                                p.border
                            },
                            RADIUS_ROW + 2.0,
                            viewport,
                        );
                        let inner = box_rect.inset(8.0, 2.0).intersect(viewport);
                        let placeholder = if description.is_empty() {
                            t!("agent-question-placeholder")
                        } else {
                            description.as_str()
                        };
                        if let Some(cursor) = draw_bar_field(
                            app,
                            frame,
                            inner,
                            &mut draft.texts[field_index],
                            placeholder,
                            field_focused,
                        ) {
                            ime_cursor = Some(cursor);
                        }
                        hits.push((hit, Hit::ElicitFocusField(field_index)));
                    } else {
                        draft.texts[field_index].view.area = Rect::default();
                    }
                    y += box_rect.h + SIDEBAR_LIST_GAP;
                }
            }
            y += SIDEBAR_GAP;
        }
    }

    // 问题、选项、自定义输入之后才是决定按钮，按阅读顺序排列并右对齐。
    let separator = Rect::new(x, y + 2.0, width, 1.0);
    if separator.y >= viewport.y && separator.y < viewport.bottom() {
        frame.rect_clipped(separator, 0.0, p.border.alpha(0.5), viewport);
    }
    let action_row = Rect::new(
        x,
        separator.bottom() + SIDEBAR_LIST_GAP,
        width,
        BUTTON_SMALL,
    );
    y = action_row.bottom() + SIDEBAR_GAP;
    let specs = [
        (t!("agent-question-cancel"), Hit::ElicitCancel, false, true),
        (
            t!("agent-question-decline"),
            Hit::ElicitDecline,
            false,
            true,
        ),
        (
            t!("agent-question-submit"),
            Hit::ElicitSubmit,
            true,
            can_submit,
        ),
    ];
    let widths: Vec<f32> = specs
        .iter()
        .map(|(label, ..)| button_width(app, frame, label).clamp(64.0, 110.0))
        .collect();
    if action_row.y >= viewport.y && action_row.bottom() <= viewport.bottom() {
        let mut actions = Actions {
            app,
            frame,
            hits: &mut hits,
        };
        let total = widths.iter().sum::<f32>() + BUTTON_GAP * (specs.len() - 1) as f32;
        let mut x = (action_row.right() - total).max(action_row.x);
        for ((label, hit, emphasized, enabled), width) in specs.into_iter().zip(widths) {
            let button = Rect::new(x, action_row.y, width, action_row.h);
            actions.button(button, label, hit, emphasized, enabled);
            x += width + BUTTON_GAP;
        }
    }

    let content_h = (y - start_y).max(0.0);
    panel.max_scroll = (content_h - viewport.h).max(0.0);
    panel.scroll = panel.scroll.min(panel.max_scroll);
    if content_h > viewport.h {
        let opacity = panel.scrollbar_opacity(app.animations_on());
        if opacity > 0.005 {
            let thumb = (viewport.h * viewport.h / content_h)
                .max(18.0)
                .min(viewport.h);
            let fraction = if panel.max_scroll > 0.0 {
                (panel.scroll / panel.max_scroll).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let thumb_y = viewport.y + (viewport.h - thumb) * fraction;
            frame.rect_clipped_compat(
                Rect::new(viewport.right() - 4.0, thumb_y, 3.0, thumb),
                p.border.alpha(p.border.a * opacity),
                2.0,
                viewport,
            );
        }
    } else {
        panel.hide_scrollbar();
    }
    panel.hits = hits;
    if let Some(cursor) = ime_cursor {
        app.ime.cursor = Some(cursor);
    }
}
