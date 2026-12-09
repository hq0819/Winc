//! Bounded ring-buffer accumulator for ACP `session/load` history replay.

use std::collections::VecDeque;

use super::*;

pub(super) const MAX_ACP_LOAD_TURNS: usize = 24;

pub(super) struct LoadingSession {
    pub(super) request_id: u64,
    turns: VecDeque<Turn>,
    base_turn_index: usize,
    in_user_phase: bool,
    user_message_id: Option<String>,
    agent_message_id: Option<String>,
    thought_message_id: Option<String>,
    next_local_id: usize,
    tool_indices: HashMap<String, (usize, usize)>,
    pub(super) deferred_events: Vec<Event>,
}

impl LoadingSession {
    pub(super) fn new(request_id: u64) -> Self {
        Self {
            request_id,
            turns: VecDeque::new(),
            base_turn_index: 0,
            in_user_phase: false,
            user_message_id: None,
            agent_message_id: None,
            thought_message_id: None,
            next_local_id: 0,
            tool_indices: HashMap::new(),
            deferred_events: Vec::new(),
        }
    }

    fn push_turn(&mut self, turn: Turn) -> usize {
        self.turns.push_back(turn);
        while self.turns.len() > MAX_ACP_LOAD_TURNS {
            self.turns.pop_front();
            self.base_turn_index += 1;
            self.tool_indices
                .retain(|_, (t_idx, _)| *t_idx >= self.base_turn_index);
        }
        self.base_turn_index + self.turns.len() - 1
    }

    fn rel_index(&self, abs_idx: usize) -> Option<usize> {
        abs_idx
            .checked_sub(self.base_turn_index)
            .filter(|&rel| rel < self.turns.len())
    }

    fn ensure_turn(&mut self, session: &str) -> usize {
        if self.turns.is_empty() {
            let turn_num = self.base_turn_index + 1;
            return self.push_turn(Turn {
                key: TurnKey {
                    session: session.to_owned(),
                    turn: format!("history-{turn_num}"),
                },
                status: TurnStatus::Completed,
                items: Vec::new(),
            });
        }
        self.base_turn_index + self.turns.len() - 1
    }

    pub(super) fn record_update(&mut self, session: &str, update: &Value) {
        match update["sessionUpdate"].as_str() {
            Some("user_message_chunk") => {
                let text = content_text(&update["content"]);
                let image = content_image(&update["content"]);
                if text.is_none() && image.is_none() {
                    return;
                }
                let msg_id = update["messageId"].as_str().filter(|id| !id.is_empty());
                let append_existing = self.in_user_phase
                    && !self.turns.is_empty()
                    && match (self.user_message_id.as_deref(), msg_id) {
                        (Some(prev), Some(curr)) => prev == curr,
                        (None, None) => true,
                        _ => false,
                    };
                if append_existing {
                    if let Some(turn) = self.turns.back_mut()
                        && let Some(item) = turn.items.last_mut()
                    {
                        if let Some(text) = text {
                            item.text
                                .push_str(prefix(text, MAX_TEXT.saturating_sub(item.text.len())));
                        }
                        if let Some(image) = image.filter(|_| item.images.len() < MAX_IMAGES) {
                            item.images.push(image);
                        }
                    }
                } else {
                    let turn_num = self.base_turn_index + self.turns.len() + 1;
                    let item_id = match msg_id {
                        Some(id) => format!("user:{id}"),
                        None => {
                            self.next_local_id += 1;
                            format!("user-local:{}", self.next_local_id)
                        }
                    };
                    let mut item = make_item(
                        item_id,
                        ItemKind::User,
                        text.map_or_else(String::new, |text| prefix(text, MAX_TEXT).into()),
                    );
                    item.images.extend(image);
                    self.push_turn(Turn {
                        key: TurnKey {
                            session: session.to_owned(),
                            turn: format!("history-{turn_num}"),
                        },
                        status: TurnStatus::Completed,
                        items: vec![item],
                    });
                    self.in_user_phase = true;
                    self.user_message_id = msg_id.map(str::to_owned);
                    self.agent_message_id = None;
                    self.thought_message_id = None;
                }
            }
            Some("agent_thought_chunk") => {
                let Some(text) = content_text(&update["content"]) else {
                    return;
                };
                self.in_user_phase = false;
                let msg_id = update["messageId"].as_str().filter(|id| !id.is_empty());
                let turn_idx = self.ensure_turn(session);
                let Some(rel) = self.rel_index(turn_idx) else {
                    return;
                };
                let append_existing = self.turns[rel]
                    .items
                    .last()
                    .is_some_and(|item| item.kind == ItemKind::Commentary)
                    && match (self.thought_message_id.as_deref(), msg_id) {
                        (Some(prev), Some(curr)) => prev == curr,
                        (None, None) => true,
                        _ => false,
                    };
                if append_existing {
                    let item = self.turns[rel].items.last_mut().expect("thought item");
                    item.text
                        .push_str(prefix(text, MAX_TEXT.saturating_sub(item.text.len())));
                } else {
                    let item_id = match msg_id {
                        Some(id) => format!("thought:{id}"),
                        None => {
                            self.next_local_id += 1;
                            format!("thought-local:{}", self.next_local_id)
                        }
                    };
                    self.thought_message_id = msg_id.map(str::to_owned);
                    self.turns[rel].items.push(make_item(
                        item_id,
                        ItemKind::Commentary,
                        prefix(text, MAX_TEXT).into(),
                    ));
                }
                self.agent_message_id = None;
            }
            Some("agent_message_chunk") => {
                let Some(text) = content_text(&update["content"]) else {
                    return;
                };
                self.in_user_phase = false;
                let msg_id = update["messageId"].as_str().filter(|id| !id.is_empty());
                let turn_idx = self.ensure_turn(session);
                let Some(rel) = self.rel_index(turn_idx) else {
                    return;
                };
                let append_existing = self.turns[rel]
                    .items
                    .last()
                    .is_some_and(|item| item.kind == ItemKind::Message)
                    && match (self.agent_message_id.as_deref(), msg_id) {
                        (Some(prev), Some(curr)) => prev == curr,
                        (None, None) => true,
                        _ => false,
                    };
                if append_existing {
                    let item = self.turns[rel].items.last_mut().expect("message item");
                    item.text
                        .push_str(prefix(text, MAX_TEXT.saturating_sub(item.text.len())));
                } else {
                    let item_id = match msg_id {
                        Some(id) => format!("message:{id}"),
                        None => {
                            self.next_local_id += 1;
                            format!("message-local:{}", self.next_local_id)
                        }
                    };
                    self.agent_message_id = msg_id.map(str::to_owned);
                    self.turns[rel].items.push(make_item(
                        item_id,
                        ItemKind::Message,
                        prefix(text, MAX_TEXT).into(),
                    ));
                }
            }
            Some("tool_call" | "tool_call_update") => {
                let Some(tool_id) = update["toolCallId"].as_str().filter(|id| !id.is_empty())
                else {
                    return;
                };
                self.in_user_phase = false;
                self.agent_message_id = None;
                self.thought_message_id = None;
                let (rel, i_idx) = if let Some(&(t_idx, i_idx)) = self.tool_indices.get(tool_id) {
                    let Some(rel) = self.rel_index(t_idx) else {
                        return;
                    };
                    (rel, i_idx)
                } else {
                    let t_idx = self.ensure_turn(session);
                    let Some(rel) = self.rel_index(t_idx) else {
                        return;
                    };
                    if self.turns[rel].items.len() >= 256 {
                        return;
                    }
                    let i_idx = self.turns[rel].items.len();
                    self.turns[rel].items.push(make_item(
                        tool_key(tool_id),
                        ItemKind::Tool,
                        String::new(),
                    ));
                    self.tool_indices.insert(tool_id.to_owned(), (t_idx, i_idx));
                    (rel, i_idx)
                };
                apply_tool_update(&mut self.turns[rel].items[i_idx], update);
            }
            Some("plan") => {
                if let Some(text) = format_plan_entries(update) {
                    self.in_user_phase = false;
                    self.agent_message_id = None;
                    let t_idx = self.ensure_turn(session);
                    let Some(rel) = self.rel_index(t_idx) else {
                        return;
                    };
                    let turn = &mut self.turns[rel];
                    if let Some(existing) = turn.items.iter_mut().find(|item| item.id == "plan") {
                        existing.text = text;
                    } else {
                        turn.items
                            .push(make_item("plan".into(), ItemKind::Plan, text));
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn finish(mut self) -> (Vec<Turn>, Vec<Event>, usize) {
        for turn in &mut self.turns {
            for item in &mut turn.items {
                if matches!(item.status.as_str(), "pending" | "inProgress") {
                    item.status.clear();
                }
            }
        }
        (
            Vec::from(self.turns),
            self.deferred_events,
            self.base_turn_index,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loading_session_keeps_agent_thoughts() {
        let mut loading = LoadingSession::new(1);
        loading.record_update(
            "s1",
            &json!({
                "sessionUpdate": "user_message_chunk",
                "messageId": "u1",
                "content": { "type": "text", "text": "go" }
            }),
        );
        loading.record_update(
            "s1",
            &json!({
                "sessionUpdate": "agent_thought_chunk",
                "messageId": "t1",
                "content": { "type": "text", "text": "first " }
            }),
        );
        loading.record_update(
            "s1",
            &json!({
                "sessionUpdate": "agent_thought_chunk",
                "messageId": "t1",
                "content": { "type": "text", "text": "second" }
            }),
        );
        loading.record_update(
            "s1",
            &json!({
                "sessionUpdate": "agent_message_chunk",
                "messageId": "a1",
                "content": { "type": "text", "text": "done" }
            }),
        );
        let (turns, _deferred, _trimmed) = loading.finish();
        let items = &turns[0].items;
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].kind, ItemKind::User);
        assert_eq!(items[1].kind, ItemKind::Commentary);
        assert_eq!(items[1].text, "first second");
        assert_eq!(items[2].kind, ItemKind::Message);
    }

    #[test]
    fn loading_session_keeps_user_images() {
        let mut loading = LoadingSession::new(1);
        loading.record_update(
            "s1",
            &json!({
                "sessionUpdate": "user_message_chunk",
                "messageId": "u1",
                "content": { "type": "image", "mimeType": "image/png", "data": "AQID" }
            }),
        );
        loading.record_update(
            "s1",
            &json!({
                "sessionUpdate": "user_message_chunk",
                "messageId": "u1",
                "content": { "type": "text", "text": "see screenshot" }
            }),
        );
        let (turns, _deferred, _trimmed) = loading.finish();
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].items.len(), 1);
        assert_eq!(turns[0].items[0].text, "see screenshot");
        assert_eq!(&*turns[0].items[0].images[0], &[1, 2, 3]);
    }

    #[test]
    fn loading_session_keeps_latest_window_and_tracks_trimmed_turns() {
        let mut loading = LoadingSession::new(7);
        for i in 1..=35 {
            loading.record_update(
                "s1",
                &json!({
                    "sessionUpdate": "user_message_chunk",
                    "messageId": format!("u{i}"),
                    "content": { "text": format!("prompt {i}") }
                }),
            );
            loading.record_update(
                "s1",
                &json!({
                    "sessionUpdate": "tool_call",
                    "toolCallId": format!("t{i}"),
                    "title": format!("tool {i}"),
                    "status": "in_progress"
                }),
            );
            loading.record_update(
                "s1",
                &json!({
                    "sessionUpdate": "agent_message_chunk",
                    "messageId": format!("a{i}"),
                    "content": { "text": format!("reply {i}") }
                }),
            );
        }

        // Update a retained tool call and verify an evicted tool ID doesn't panic.
        loading.record_update(
            "s1",
            &json!({
                "sessionUpdate": "tool_call_update",
                "toolCallId": "t35",
                "status": "completed",
                "rawOutput": "ok"
            }),
        );

        let (turns, _deferred, trimmed) = loading.finish();
        assert_eq!(turns.len(), MAX_ACP_LOAD_TURNS);
        assert_eq!(trimmed, 35 - MAX_ACP_LOAD_TURNS);
        assert_eq!(turns.first().unwrap().key.turn, "history-12");
        assert_eq!(turns.last().unwrap().key.turn, "history-35");
        assert_eq!(turns.first().unwrap().items[0].text, "prompt 12");
        assert_eq!(turns.last().unwrap().items[1].status, "completed");
        assert_eq!(turns.last().unwrap().items[1].output, "ok");
    }
}
