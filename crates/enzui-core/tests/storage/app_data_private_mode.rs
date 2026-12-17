//! Refusing a pre-existing public directory must leave its permissions intact.

#![allow(
    missing_docs,
    unreachable_pub,
    clippy::missing_panics_doc,
    clippy::missing_errors_doc,
    clippy::panic,
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::print_stdout,
    clippy::string_slice,
    clippy::missing_assert_message,
    reason = "a test crate reports by panicking and printing, and none of it is public API"
)]
use std::path::{Path, PathBuf};

use enzui_core::app_data::{AppDataError, AppDataResolver, AppId};

fn scratch(tag: &str) -> PathBuf {
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "app-data-private-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&base).expect("mkdir scratch");
    base
}

fn app() -> AppId {
    AppId::new("enzui-remote").expect("valid app id")
}

#[cfg(unix)]
fn dir_mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::symlink_metadata(path)
        .expect("stat leaf")
        .permissions()
        .mode()
        & 0o7777
}

#[cfg(unix)]
#[test]
fn refuses_existing_lax_leaf_without_chmod() {
    use std::os::unix::fs::PermissionsExt;
    let root = scratch("refuse-lax");
    let data_home = root.join("data");
    std::fs::create_dir_all(&data_home).unwrap();

    // A pre-existing lax directory left by an older, unhardened build (or
    // by `mkdir -p` in a shell script) must not be silently trusted — that
    // would re-open the exact leak this rung closes — and must not be
    // silently chmod'd — that would fight a user-configured mode and hide
    // the surprise from the caller.
    let leaf = data_home.join(app().as_str());
    std::fs::create_dir_all(&leaf).unwrap();
    std::fs::set_permissions(&leaf, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(dir_mode(&leaf), 0o755, "planted directory must be 0o755");

    let r = AppDataResolver::new(Some(&data_home), None::<&str>);
    match r.ensure(&app()) {
        Err(AppDataError::Create { path, message }) => {
            assert_eq!(path, leaf);
            assert!(
                message.contains("755") || message.contains("group/other"),
                "the refusal must name the offending mode, got {message:?}"
            );
        }
        other => panic!("a 0o755 pre-existing leaf must be refused, got {other:?}"),
    }
    assert_eq!(
        dir_mode(&leaf),
        0o755,
        "a refusal must not chmod the directory it refused"
    );
}
