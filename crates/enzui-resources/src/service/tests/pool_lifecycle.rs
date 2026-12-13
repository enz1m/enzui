/// Number of live OS threads belonging to this pool, read straight from the
/// kernel via each task's `comm` name.
fn live_pool_threads(prefix: &str) -> usize {
    let mut count = 0;
    let Ok(tasks) = std::fs::read_dir("/proc/self/task") else {
        panic!("/proc/self/task must be readable on Linux");
    };
    for task in tasks.flatten() {
        if let Ok(comm) = std::fs::read_to_string(task.path().join("comm"))
            && comm.trim_end().starts_with(prefix)
        {
            count += 1;
        }
    }
    count
}

/// [`settle_pool_threads`] with an explicit bound.
fn settle_pool_threads_within(prefix: &str, bound: Duration) -> usize {
    let deadline = Instant::now() + bound;
    loop {
        let now = live_pool_threads(prefix);
        if now == 0 || Instant::now() >= deadline {
            return now;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Wait until `probe` returns `expected`, or the deadline expires; return the
/// final observation.
fn settle(mut probe: impl FnMut() -> usize, expected: usize) -> usize {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let now = probe();
        if now == expected || Instant::now() >= deadline {
            return now;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

// Absorbs host scheduling noise while staying far below the stall a missing
// deadline or detach would produce.
const SERVICE_DROP_SLACK: Duration = Duration::from_millis(500);
