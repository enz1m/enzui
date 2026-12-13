#[path = "../../../enzui-core/tests/support/activation_child.rs"]
mod activation_child;
#[path = "../../../enzui-core/tests/support/private_bus.rs"]
mod private_bus;

use super::super::*;
use activation_child::{ReapedChild, child_activation_environment};
use enzui_test_support::test_scratch::ScratchDir;
use private_bus::PrivateBus;
use std::process::{Command, Stdio};
use std::time::Duration;

const APP: &str = "org.enzui.ClaimContextFixture";
const ROLE: &str = "ENZUI_CLAIM_CONTEXT_FIXTURE";
const ACK: &str = "ENZUI_CLAIM_CONTEXT_ACK";

fn profile(installed: bool) -> ScratchDir {
    let root = ScratchDir::new_restricted("claim");
    for name in ["home", "config", "state", "data", "system", "runtime"] {
        std::fs::create_dir(root.path().join(name)).unwrap();
    }
    if installed {
        let directory = root.path().join("data/dbus-1/services");
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(
            directory.join(format!("{APP}.service")),
            format!(
                "[D-BUS Service]\nName={APP}\nExec={} --agent-background\n",
                std::env::current_exe().unwrap().display(),
            ),
        )
        .unwrap();
    }
    root
}

fn fixture(
    bus: &PrivateBus,
    root: &ScratchDir,
    provisioned: bool,
    expectation: &str,
    wayland: Option<&str>,
    x11: Option<&str>,
) {
    let acknowledged = root.path().join("claim-acknowledged");
    if acknowledged.exists() {
        std::fs::remove_file(&acknowledged).unwrap();
    }
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "tests::launch_context::desktop_claim_fixture",
            "--nocapture",
        ])
        .env(ROLE, expectation)
        .env(ACK, &acknowledged)
        .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
        .env("HOME", root.path().join("home"))
        .env("XDG_CONFIG_HOME", root.path().join("config"))
        .env("XDG_STATE_HOME", root.path().join("state"))
        .env("XDG_DATA_HOME", root.path().join("data"))
        .env("XDG_DATA_DIRS", root.path().join("system"))
        .env("XDG_RUNTIME_DIR", root.path().join("runtime"))
        .env_remove("ENZUI_APP_CREDENTIAL")
        .env_remove("ENZUI_CENTER_CREDENTIAL")
        .env_remove("ENZUI_CENTER_SOCKET")
        .env_remove("XDG_ACTIVATION_TOKEN")
        .env_remove("DESKTOP_STARTUP_ID")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::null());
    if provisioned {
        let credential = root.path().join("credential.json");
        std::fs::write(&credential, "{}").unwrap();
        command
            .env("ENZUI_APP_CREDENTIAL", credential)
            .env("ENZUI_CENTER_SOCKET", root.path().join("unused.sock"));
    }
    for (name, value) in [
        ("XDG_ACTIVATION_TOKEN", wayland),
        ("DESKTOP_STARTUP_ID", x11),
    ] {
        if let Some(value) = value {
            command.env(name, value);
        }
    }
    let mut child = ReapedChild(command.spawn().unwrap());
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(status.success(), "desktop claim fixture failed");
            assert_eq!(std::fs::read_to_string(&acknowledged).unwrap(), expectation);
            return;
        }
        assert!(
            Instant::now() < deadline,
            "desktop claim fixture did not exit"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn forwarded_context(installed: bool, windowless: bool) {
    let bus = PrivateBus::spawn();
    let root = profile(installed);
    let service = ApplicationService::connect_to_address(APP, &bus.address).unwrap();
    let mut process = if windowless {
        AgentProcess::<()>::windowless(Some(service), Arc::new(TaskHost::spawn().unwrap()))
    } else {
        AgentProcess::<()>::desktop(Some(service))
    };
    for (wayland, x11, expected) in [
        (
            Some("same-opaque-value"),
            None,
            "unset\nsame-opaque-value\n",
        ),
        (
            None,
            Some("same-opaque-value"),
            "same-opaque-value\nunset\n",
        ),
        (
            Some("wayland-field"),
            Some("x11-field"),
            "x11-field\nwayland-field\n",
        ),
    ] {
        fixture(&bus, &root, !installed, "forwarded", wayland, x11);
        let mut calls = process.take_application_calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(process.wants_present(), windowless);
        let call = calls.pop().unwrap();
        assert_eq!(call.context_error, None);
        assert_eq!(
            child_activation_environment(call.context.expect("startup context was lost")),
            expected
        );
    }
}

#[test]
fn desktop_claim_fixture() {
    let Ok(expectation) = std::env::var(ROLE) else {
        return;
    };
    let claim = claim_desktop(APP, ApplicationIntent::Activate);
    let observed = match claim {
        Ok(DesktopClaim::Forwarded) => "forwarded",
        Ok(DesktopClaim::Owner(_)) => "owner",
        Ok(DesktopClaim::Independent) => "independent",
        Err(ApplicationServiceError::InvalidRequest) => "invalid",
        Err(error) => panic!("desktop claim failed: {error}"),
    };
    assert_eq!(observed, expectation);
    if expectation == "owner" {
        assert_eq!(
            std::env::var("DESKTOP_STARTUP_ID").unwrap(),
            "retained-startup"
        );
    }
    std::fs::write(std::env::var_os(ACK).unwrap(), expectation).unwrap();
}

// Queue activation before the subscription exists to exercise the startup race.
