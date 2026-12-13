use super::*;
use crate::center::protocol::{AgentCaller, AppMetadata};
use crate::secret::Secret;
use serde_json::json;
use std::time::Duration as StdDuration;

pub(super) fn app_credential() -> AppCredential {
    AppCredential {
        id: "org.enzui.Example".into(),
        display_name: "Example".into(),
        secret: Secret::new(vec![7u8; 32]),
    }
}

pub(super) fn registration() -> AppRegistration {
    AppRegistration {
        app: AppMetadata {
            id: "org.enzui.Example".into(),
            name: "Example".into(),
            description: "d".into(),
            version: "1.0.0".into(),
        },
        functions: Vec::new(),
    }
}

fn write_credential_file(path: &std::path::Path) {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let secret_hex = "07".repeat(32);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .expect("create credential");
    file.write_all(
        format!(
            "{{\"version\":1,\"kind\":\"app\",\"id\":\"org.enzui.Example\",\"display_name\":\"Example\",\"secret\":\"{secret_hex}\"}}"
        )
        .as_bytes(),
    )
    .expect("write credential");
}

// Binds a real listening socket at `parent/socket`, forcing the socket to
// 0600 and the parent to `mode` regardless of umask.
pub(super) fn listening_socket(
    parent: &std::path::Path,
    mode: u32,
) -> (std::os::unix::net::UnixListener, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(parent).expect("create parent");
    let path = parent.join("socket");
    let listener = std::os::unix::net::UnixListener::bind(&path).expect("bind");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).expect("chmod");
    std::fs::set_permissions(parent, std::fs::Permissions::from_mode(mode)).expect("chmod parent");
    (listener, path)
}

fn test_shared() -> Arc<Shared> {
    Arc::new(Shared::new().expect("connector shared state"))
}

pub(super) fn config_for(socket_path: PathBuf, dir: &std::path::Path) -> ConnectorConfig {
    let credential_path = dir.join("app.cred");
    write_credential_file(&credential_path);
    ConnectorConfig::new(socket_path, credential_path, registration())
}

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
    }
}
