use super::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static MARKER_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn sh(script: &str, stdout: usize, stderr: usize, deadline: Duration) -> ProcessRequest {
    ProcessRequest::new("/bin/sh", StdinPolicy::Null, stdout, stderr, deadline)
        .arg("-c")
        .arg(script)
}

struct Marker {
    _scratch: enzui_test_support::test_scratch::ScratchDir,
    path: PathBuf,
}

impl std::ops::Deref for Marker {
    type Target = Path;
    fn deref(&self) -> &Self::Target {
        &self.path
    }
}

impl AsRef<Path> for Marker {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

fn marker(tag: &str) -> Marker {
    let sequence = MARKER_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let scratch =
        enzui_test_support::test_scratch::ScratchDir::new(&format!("pt-{tag}-{sequence}"));
    let path = scratch.join(format!(
        "enzui-process-transport-{tag}-{}-{sequence}",
        std::process::id()
    ));
    Marker {
        _scratch: scratch,
        path,
    }
}

fn fixture_pids(marker: &Path) -> (u32, u32) {
    let until = Instant::now() + Duration::from_secs(1);
    loop {
        if let Ok(text) = std::fs::read_to_string(marker) {
            let mut fields = text.split_whitespace();
            let leader = fields
                .next()
                .expect("fixture leader pid")
                .parse()
                .expect("numeric leader pid");
            let descendant = fields
                .next()
                .expect("fixture descendant pid")
                .parse()
                .expect("numeric descendant pid");
            return (leader, descendant);
        }
        assert!(Instant::now() < until, "fixture did not publish its PIDs");
        thread::sleep(POLL_INTERVAL);
    }
}

fn proc_state(pid: u32) -> Option<String> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    Some(
        stat.rsplit_once(") ")?
            .1
            .split_whitespace()
            .next()?
            .to_owned(),
    )
}

mod background_scope;
mod sensitive;
