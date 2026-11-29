use std::collections::BTreeMap;

use super::Json;

/// Approval and sandbox settings for a new turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PermissionMode {
    /// Ask the user to approve access outside the workspace sandbox.
    #[default]
    Ask,
    /// Route approval requests to Codex automatic review.
    AutoReview,
    /// Run without filesystem or network sandboxing.
    FullAccess,
}

/// Per-agent saved defaults restored for new sessions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentPreferences {
    /// Last selected execution/permission mode ID (for ACP agents).
    pub mode: Option<String>,
    /// Last selected model ID.
    pub model: Option<String>,
    /// Last selected reasoning effort / thinking level.
    pub effort: Option<String>,
}

impl AgentPreferences {
    /// Returns whether no preference has been stored.
    pub fn is_empty(&self) -> bool {
        self.mode.is_none() && self.model.is_none() && self.effort.is_none()
    }
}

/// Reads `"agentPermissions"` from the root `state.json` object.
pub(super) fn read_agent_permissions(root: &BTreeMap<String, Json>) -> PermissionMode {
    match root.get("agentPermissions").and_then(Json::as_str) {
        Some("autoReview") => PermissionMode::AutoReview,
        Some("fullAccess") => PermissionMode::FullAccess,
        _ => PermissionMode::Ask,
    }
}

/// 从 `state.json` 的 `agentPreferences` 一节读出各 Agent 保存的授权方式、模型与推理强度。
pub(super) fn read_agent_preferences(
    root: &BTreeMap<String, Json>,
) -> BTreeMap<String, AgentPreferences> {
    let Some(entries) = root.get("agentPreferences").and_then(Json::as_object) else {
        return BTreeMap::new();
    };
    let text = |obj: &BTreeMap<String, Json>, key: &str| {
        obj.get(key)
            .and_then(Json::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    entries
        .iter()
        .filter(|(agent, _)| !agent.is_empty())
        .filter_map(|(agent, value)| {
            let obj = value.as_object()?;
            let prefs = AgentPreferences {
                mode: text(obj, "mode"),
                model: text(obj, "model"),
                effort: text(obj, "effort"),
            };
            (!prefs.is_empty()).then(|| (agent.clone(), prefs))
        })
        .collect()
}

/// Appends `"agentPermissions"` and `"agentPreferences"` fields to `fields` for serialization.
pub(super) fn write_agent_fields(
    permissions: PermissionMode,
    preferences: &BTreeMap<String, AgentPreferences>,
    fields: &mut Vec<(&'static str, Json)>,
) {
    let permissions = match permissions {
        PermissionMode::Ask => None,
        PermissionMode::AutoReview => Some("autoReview"),
        PermissionMode::FullAccess => Some("fullAccess"),
    };
    if let Some(permissions) = permissions {
        fields.push(("agentPermissions", Json::String(permissions.into())));
    }
    if let Some(preferences) = agent_preferences_json(preferences) {
        fields.push(("agentPreferences", preferences));
    }
}

/// 返回写进 `state.json` 的各 Agent 偏好；全部为空时返回 `None`。
fn agent_preferences_json(preferences: &BTreeMap<String, AgentPreferences>) -> Option<Json> {
    let entries: Vec<(String, Json)> = preferences
        .iter()
        .filter(|(agent, prefs)| !agent.is_empty() && !prefs.is_empty())
        .filter_map(|(agent, prefs)| {
            let mut items = Vec::new();
            if let Some(mode) = prefs.mode.as_deref().filter(|s| !s.is_empty()) {
                items.push(("mode", Json::String(mode.to_owned())));
            }
            if let Some(model) = prefs.model.as_deref().filter(|s| !s.is_empty()) {
                items.push(("model", Json::String(model.to_owned())));
            }
            if let Some(effort) = prefs.effort.as_deref().filter(|s| !s.is_empty()) {
                items.push(("effort", Json::String(effort.to_owned())));
            }
            (!items.is_empty()).then(|| (agent.clone(), Json::object(items)))
        })
        .collect();
    (!entries.is_empty()).then(|| Json::Object(entries.into_iter().collect()))
}

#[cfg(test)]
mod tests {
    use super::super::State;
    use super::*;

    #[test]
    fn codex_permission_modes_round_trip() {
        for mode in [
            PermissionMode::Ask,
            PermissionMode::AutoReview,
            PermissionMode::FullAccess,
        ] {
            let state = State {
                agent_permissions: mode,
                ..State::default()
            };
            assert_eq!(State::parse(&state.to_json()).agent_permissions, mode);
        }
        assert_eq!(
            State::parse(r#"{"agentPermissions":"unknown"}"#).agent_permissions,
            PermissionMode::Ask
        );
    }

    #[test]
    fn agent_preferences_round_trip_per_agent_and_ignore_empty_entries() {
        let state = State {
            agent_preferences: [
                (
                    "antigravity".into(),
                    AgentPreferences {
                        mode: Some("auto".into()),
                        model: Some("gemini-4-neon".into()),
                        effort: Some("high".into()),
                    },
                ),
                (
                    "stale".into(),
                    AgentPreferences {
                        mode: Some("yolo".into()),
                        model: None,
                        effort: None,
                    },
                ),
                ("empty".into(), AgentPreferences::default()),
            ]
            .into(),
            ..State::default()
        };
        let parsed = State::parse(&state.to_json());
        assert_eq!(parsed.agent_preferences.len(), 2);
        assert_eq!(
            parsed.agent_preferences.get("antigravity"),
            Some(&AgentPreferences {
                mode: Some("auto".into()),
                model: Some("gemini-4-neon".into()),
                effort: Some("high".into()),
            })
        );
        assert_eq!(
            parsed.agent_preferences.get("stale"),
            Some(&AgentPreferences {
                mode: Some("yolo".into()),
                model: None,
                effort: None,
            })
        );
        assert!(!parsed.agent_preferences.contains_key("empty"));

        let malformed = State::parse(
            r#"{"agentPreferences":{"": {"mode":"x"}, "bad": 123, "blank": {"mode":""}, "claude":{"mode":"plan","effort":""}}}"#,
        );
        assert_eq!(malformed.agent_preferences.len(), 1);
        assert_eq!(
            malformed.agent_preferences.get("claude"),
            Some(&AgentPreferences {
                mode: Some("plan".into()),
                model: None,
                effort: None,
            })
        );
    }
}
