use super::*;
use crate::center::protocol::AgentCaller;
use serde_json::json;

// Binds a real listening socket at `parent/socket`, forcing the socket to
// 0600 and the parent to `mode` regardless of umask.
pub(super) fn invocation_named(invocation_id: &Uuid, function_id: &str) -> Invocation {
    Invocation {
        invocation_id: invocation_id.clone(),
        function_id: function_id.into(),
        arguments: json!({"text": "hi"}),
        caller: AgentCaller {
            credential_id: "agent.reviewer".into(),
            display_name: "Reviewer".into(),
            session_id: Uuid::new_v4().expect("entropy"),
        },
        deadline_unix_ms: 0,
        idempotency_key: None,
        approved_subject: None,
    }
}
