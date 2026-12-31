use super::*;
use crate::center::protocol::{AgentCaller, ConsentScope, FunctionRisk};
use crate::center::registry::{AppFunction, FunctionSpec};
use serde::Deserialize;
use serde_json::json;

#[derive(Debug, PartialEq, Deserialize)]
struct Echo {
    text: String,
}

#[derive(Debug, PartialEq)]
enum Call {
    Echo(String),
}

fn registry() -> AppFunctionRegistry<Call> {
    let spec = FunctionSpec::new(
        "echo",
        "Echo",
        "Returns its text.",
        json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["text"],
            "properties": {"text": {"type": "string"}}
        }),
        json!({"type": "object"}),
        FunctionRisk::ReadOnly,
        vec![ConsentScope::Once],
    )
    .max_result_bytes(64);
    AppFunctionRegistry::from_functions(vec![
        AppFunction::typed(spec, |input: Echo| Call::Echo(input.text)).expect("valid spec"),
    ])
    .expect("valid registry")
}

fn invocation(function_id: &str, arguments: Value) -> Invocation {
    Invocation {
        invocation_id: Uuid::new_v4().expect("entropy"),
        function_id: function_id.into(),
        arguments,
        caller: AgentCaller {
            credential_id: "agent.test".into(),
            display_name: "Test".into(),
            session_id: Uuid::new_v4().expect("entropy"),
        },
        deadline_unix_ms: 0,
        idempotency_key: None,
        approved_subject: None,
    }
}

fn invoke(host: &mut CenterHost<Call>, invocation: Invocation) -> CenterTurn<Call> {
    host.receive_with_ends(ConnectorEvent::Invoke(Box::new(invocation)))
        .turn
}

fn failure_code(events: &[InvocationEvent]) -> Option<&str> {
    events.iter().find_map(|event| match event {
        InvocationEvent::Failed { code, .. } => Some(code.as_str()),
        _ => None,
    })
}

#[test]
fn an_unknown_function_fails_closed() {
    let mut host = CenterHost::offline(registry());
    assert!(matches!(
        invoke(&mut host, invocation("delete_everything", json!({}))),
        CenterTurn::Handled
    ));
    assert_eq!(failure_code(&host.take_sent()), Some("unknown_function"));
}

/// A connection that never drains ends its calls instead of losing their
/// answers silently.
#[test]
fn an_outbox_that_overflows_ends_the_sessions_calls() {
    let mut host = CenterHost::offline(registry());
    let (connector, _never_drained) = crate::center::connector::detached(1);
    host.connector = Some(connector);
    for _ in 0..OUTBOX_CAPACITY + 2 {
        let _ = invoke(&mut host, invocation("echo", json!({"text": "hi"})));
    }
    let ended = host.poll_ended();
    assert!(!ended.is_empty(), "the calls ended");
    assert!(
        ended
            .iter()
            .all(|end| end.reason == EndReason::Disconnected)
    );
    assert_eq!(host.live_calls(), 0);
}

/// The person approves what the app described. The approved call names that
/// description, and the item having changed since then refuses it.
#[test]
fn a_call_approved_for_another_state_of_the_item_is_refused() {
    use crate::center::{Subject, SubjectLabel, TARGET_CHANGED};

    #[derive(Debug)]
    enum Ask {
        Echo(String),
        Describe(Box<Ask>),
    }
    let spec = FunctionSpec::new(
        "delete",
        "Delete",
        "Deletes a note.",
        json!({"type": "object"}),
        json!({"type": "object"}),
        FunctionRisk::Destructive,
        vec![ConsentScope::Once],
    );
    let mut registry =
        AppFunctionRegistry::from_functions([AppFunction::typed(spec, |input: Echo| {
            Ask::Echo(input.text)
        })
        .expect("valid spec")])
        .expect("valid registry");
    registry
        .describe_subjects(&["delete"], Ask::Describe)
        .expect("described");
    let mut host = CenterHost::offline(registry);
    let subject = |note: &str| Subject::new("note-7").quote(SubjectLabel::Item, note);

    let turn = host
        .receive_with_ends(ConnectorEvent::Describe(Box::new(invocation(
            "delete",
            json!({"text": "note-7"}),
        ))))
        .turn;
    let CenterTurn::Call(call, Ask::Describe(described)) = turn else {
        panic!("the app is asked to describe the call");
    };
    assert!(matches!(*described, Ask::Echo(id) if id == "note-7"));
    host.complete(call, subject("Milk").answer());
    let version = host
        .take_sent()
        .into_iter()
        .find_map(|event| match event {
            InvocationEvent::Completed { result, .. } => {
                result["version"].as_str().map(str::to_owned)
            }
            _ => None,
        })
        .expect("a described version");

    let mut approved = invocation("delete", json!({"text": "note-7"}));
    approved.approved_subject = Some(version);
    let turn = host
        .receive_with_ends(ConnectorEvent::Invoke(Box::new(approved)))
        .turn;
    let CenterTurn::Call(call, _) = turn else {
        panic!("the approved call arrives");
    };
    assert_eq!(subject("Milk").confirm(call.approved_subject()), Ok(()));
    assert_eq!(
        subject("Tax papers")
            .confirm(call.approved_subject())
            .map_err(|failure| failure.code),
        Err(TARGET_CHANGED)
    );
}

fn keyed(caller: &str, text: &str) -> Invocation {
    let mut call = invocation("echo", json!({"text": text}));
    call.idempotency_key = Some("k-1".into());
    call.caller.credential_id = caller.into();
    call
}

/// A stored result answers only the same caller's same request: another
/// caller's identical key runs afresh, and the key reused with other
/// arguments is refused instead of answered with the old result.
#[test]
fn an_idempotent_replay_is_bound_to_its_caller_and_arguments() {
    let mut host = CenterHost::offline(registry());
    let CenterTurn::Call(call, _) = invoke(&mut host, keyed("agent.a", "hi")) else {
        panic!("the first call runs");
    };
    host.complete(call, json!({"echo": "hi"}));
    let _ = host.take_sent();

    // The same caller and request: replayed, not run again.
    assert!(matches!(
        invoke(&mut host, keyed("agent.a", "hi")),
        CenterTurn::Handled
    ));
    assert!(host.take_sent().iter().any(|event| matches!(
        event,
        InvocationEvent::Completed { result, .. } if *result == json!({"echo": "hi"})
    )));

    // Another caller with the same key runs its own call.
    assert!(matches!(
        invoke(&mut host, keyed("agent.b", "hi")),
        CenterTurn::Call(..)
    ));

    // The same caller and key with other arguments is refused.
    assert!(matches!(
        invoke(&mut host, keyed("agent.a", "bye")),
        CenterTurn::Handled
    ));
    assert_eq!(
        failure_code(&host.take_sent()),
        Some("idempotency_conflict")
    );
}

/// Inside a Flatpak sandbox `$XDG_STATE_HOME` is the app's own, while MCP
/// Center enrolls the credential in the host's state directory, which the
/// app is granted read-only: discovery finds it there. Outside a sandbox the
/// host directory is not consulted.
///
/// Sabotage: drop the `FLATPAK_ID` lookup, or consult the host directory
/// without it.
#[test]
fn a_flatpak_app_finds_its_credential_in_the_host_state_directory() {
    let root = crate::center::tests_support::scratch_dir("flatpak-credential");
    let home = root.join("home");
    let enrolled = home.join(".local/state/enzui/apps/org.example.Flat.credential.json");
    std::fs::create_dir_all(enrolled.parent().unwrap()).unwrap();
    std::fs::write(&enrolled, b"{}").unwrap();
    let sandbox_state = home.join(".var/app/org.example.Flat/.local/state");
    let discover = |flatpak: bool| {
        CenterProvision::discover_with("org.example.Flat", |key| match key {
            "HOME" => Some(home.clone().into_os_string()),
            "XDG_STATE_HOME" => Some(sandbox_state.clone().into_os_string()),
            "XDG_CONFIG_HOME" => Some(
                home.join(".var/app/org.example.Flat/config")
                    .into_os_string(),
            ),
            "FLATPAK_ID" if flatpak => Some("org.example.Flat".into()),
            "ENZUI_CENTER_SOCKET" => Some("/run/user/1000/enzui/center.sock".into()),
            _ => None,
        })
    };
    let found = discover(true).expect("the host credential is found in the sandbox");
    assert_eq!(found.credential_path, enrolled);
    assert_eq!(discover(false), None);
}
