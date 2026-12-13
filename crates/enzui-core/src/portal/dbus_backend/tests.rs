use super::*;

const _: fn() = || {
    fn assert_send<T: Send>() {}
    assert_send::<DbusBackend>();
};

fn all_processed_closes(log: &DrainLog) -> Vec<RequestId> {
    let mut all = log.wire_attempts.clone();
    all.extend_from_slice(&log.receipts_only);
    all
}

// Use a nonexistent private bus address so the fixture cannot contact the ambient portal.
fn drain_test_backend() -> DbusBackend {
    static DRAIN_CTR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = DRAIN_CTR.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let addr = format!(
        "unix:path=/nonexistent/enzui-portal-drain-{}-{n}",
        std::process::id()
    );
    let mut b = DbusBackend::with_address(Some(addr)).expect("backend with private address");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while b.probe_availability() == Availability::Initialising {
        assert!(
            std::time::Instant::now() < deadline,
            "the nonexistent-address probe must settle fast"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    {
        let mut s = lock_shared(&b.shared);
        s.available = true;
        s.unique_name = Some(":1.999".into());
        s.portal_present = Some(true);
        s.portal_owner = Some(":1.1".to_owned());
        s.unavailable_reason = None;
    }
    b.probed = true;
    b
}

pub(super) fn wait_drain_log<F: Fn(&DrainLog) -> bool>(
    drain_log: &std::sync::Arc<(std::sync::Mutex<DrainLog>, std::sync::Condvar)>,
    predicate: F,
    timeout: std::time::Duration,
) -> DrainLog {
    let (lock, cvar) = &**drain_log;
    let deadline = std::time::Instant::now() + timeout;
    let mut log = lock.lock().unwrap();
    while !predicate(&log) {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            break;
        }
        let (guard, _) = cvar.wait_timeout(log, remaining).unwrap();
        log = guard;
    }
    DrainLog {
        wire_attempts: log.wire_attempts.clone(),
        receipts_only: log.receipts_only.clone(),
        worker_exited: log.worker_exited,
        response_dropped: log.response_dropped.clone(),
        delayed_inserts: log.delayed_inserts.clone(),
    }
}
