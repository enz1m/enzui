use super::*;
use std::time::Instant;

const WAIT: Duration = Duration::from_secs(3);

fn until(mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !ready() {
        assert!(Instant::now() < deadline, "task condition did not settle");
        std::thread::sleep(Duration::from_millis(2));
    }
}

struct FutureDrop(Arc<AtomicUsize>);
impl Drop for FutureDrop {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::AcqRel);
    }
}
