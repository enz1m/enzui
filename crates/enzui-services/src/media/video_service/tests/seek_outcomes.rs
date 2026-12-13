use super::*;

fn queue_service(capacity: usize) -> (VideoService, std::sync::mpsc::Receiver<Command>) {
    let (commands, receiver) = std::sync::mpsc::sync_channel(capacity);
    (
        VideoService {
            commands,
            shared: Arc::new(Shared::default()),
            generation: Generation::FIRST,
        },
        receiver,
    )
}

#[test]
fn admission_backpressure_is_nonblocking_and_does_not_leak_receipts() {
    let (service, receiver) = queue_service(1);
    let first = service
        .request_seek(Duration::ZERO, SeekMode::Fast)
        .unwrap();
    for _ in 0..VIDEO_SEEK_CAPACITY + 1 {
        assert_eq!(
            service.request_seek(Duration::ZERO, SeekMode::Fast),
            Err(SeekAdmissionError::Full)
        );
    }
    assert_eq!(service.shared.lock().seeks.take().len(), 0);
    assert!(
        matches!(receiver.try_recv().unwrap(), Command::TrackedSeek(request) if request == first)
    );
    service.shared.seek_outcome(SeekOutcome {
        request: first,
        target: Duration::ZERO,
        actual: Some(Duration::ZERO),
        result: Ok(()),
    });
    assert_eq!(service.take_seek_outcomes().len(), 1);
    for _ in 0..VIDEO_SEEK_CAPACITY {
        let request = service
            .request_seek(Duration::ZERO, SeekMode::Fast)
            .unwrap();
        receiver.try_recv().unwrap();
        service.shared.seek_outcome(SeekOutcome {
            request,
            target: Duration::ZERO,
            actual: None,
            result: Err(SeekRejection::NotReady),
        });
    }
    assert_eq!(service.take_seek_outcomes().len(), VIDEO_SEEK_CAPACITY);
}
