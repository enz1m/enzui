/// A transport that blocks until released, so admitted work stays admitted.
fn blocked_service(capacity: usize, bytes: u64) -> (ImageService, Arc<(Mutex<bool>, Condvar)>) {
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let service = pool(ImageService::new(
        ControlledTransport {
            calls: Arc::new(AtomicUsize::new(0)),
            aborted: Arc::new(AtomicUsize::new(0)),
            gate: Arc::clone(&gate),
        },
        ServiceConfig {
            worker_threads: 1,
            max_inflight_jobs: capacity,
            max_inflight_request_bytes: bytes,
            ..config()
        },
    ));
    (service, gate)
}

fn release(gate: &Arc<(Mutex<bool>, Condvar)>) {
    let (lock, cv) = &**gate;
    *lock.lock().unwrap() = true;
    cv.notify_all();
}
