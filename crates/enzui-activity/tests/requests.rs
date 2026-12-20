#![allow(
    missing_docs,
    unreachable_pub,
    clippy::missing_panics_doc,
    clippy::unwrap_used,
    clippy::panic,
    clippy::missing_assert_message,
    reason = "a test crate reports by panicking, and none of it is public API"
)]

use enzui_activity::{Outcome, Publisher, Request, Status};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// A broker that acknowledges every command, reports what it receives and
/// writes whatever the test sends it, unsolicited, to the publisher.
struct Broker {
    _directory: tempfile::TempDir,
    socket: std::path::PathBuf,
    frames: mpsc::Receiver<Value>,
    push: mpsc::Sender<Value>,
}

impl Broker {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("service.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let (frames_tx, frames) = mpsc::channel();
        let (push, push_rx) = mpsc::channel::<Value>();
        thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_millis(20)))
                .unwrap();
            let mut writer: UnixStream = stream.try_clone().unwrap();
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            loop {
                while let Ok(frame) = push_rx.try_recv() {
                    writeln!(writer, "{frame}").unwrap();
                }
                match reader.read_line(&mut line) {
                    Ok(0) => return,
                    Ok(_) => {}
                    Err(error)
                        if matches!(
                            error.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) =>
                    {
                        continue;
                    }
                    Err(_) => return,
                }
                let value: Value = serde_json::from_str(&line).unwrap();
                line.clear();
                let reply = if value["op"] == "publish" {
                    json!({"op":"ready", "version":1, "lease_ms":90000, "heartbeat_ms":30000, "rate_per_second":4, "burst":8})
                } else {
                    json!({"op":"ack", "revision":1, "changed":true})
                };
                // A queued request goes out ahead of the reply, as the broker may send it.
                while let Ok(frame) = push_rx.try_recv() {
                    writeln!(writer, "{frame}").unwrap();
                }
                if frames_tx.send(value).is_err() {
                    return;
                }
                writeln!(writer, "{reply}").unwrap();
            }
        });
        Self {
            _directory: directory,
            socket,
            frames,
            push,
        }
    }

    fn next(&self, op: &str) -> Value {
        loop {
            let frame = self
                .frames
                .recv_timeout(Duration::from_secs(8))
                .unwrap_or_else(|error| panic!("waiting for {op}: {error}"));
            if frame["op"] == op {
                return frame;
            }
        }
    }
}

#[test]
fn cancel_reaches_only_opted_in_jobs_and_outcome_stays_with_the_producer() {
    let broker = Broker::new();
    let publisher = Publisher::at_socket("dev.enzim.Files", broker.socket.clone()).unwrap();
    let job = publisher.start(Status::running("Copying files")).unwrap();
    job.set_cancellable(true).unwrap();
    job.set_symbol(Some("copy")).unwrap();
    let plain = publisher.start(Status::running("Indexing")).unwrap();
    let (requests_tx, requests) = mpsc::channel();
    job.on_request(move |request| requests_tx.send(request).unwrap());
    let (plain_tx, plain_requests) = mpsc::channel();
    plain.on_request(move |request| plain_tx.send(request).unwrap());

    let batch = broker.next("batch");
    let works = batch["works"].as_array().unwrap();
    let copy = works
        .iter()
        .find(|work| work["label"] == "Copying files")
        .unwrap();
    let index = works
        .iter()
        .find(|work| work["label"] == "Indexing")
        .unwrap();
    assert_eq!(copy["cancellable"], true);
    assert_eq!(copy["symbol"], "copy");
    assert!(index.get("cancellable").is_none() && index.get("symbol").is_none());

    // Sent while the publisher waits for an acknowledgement, and while it idles.
    broker
        .push
        .send(json!({"op":"cancel", "job": index["job"]}))
        .unwrap();
    broker
        .push
        .send(json!({"op":"cancel", "job": copy["job"]}))
        .unwrap();
    job.set_progress(None, Some(5000)).unwrap();
    assert_eq!(
        requests.recv_timeout(Duration::from_secs(8)).unwrap(),
        Request::Cancel
    );
    assert!(job.cancel_requested());
    assert!(plain_requests.try_recv().is_err() && !plain.cancel_requested());

    // The shell's request never finishes the job by itself.
    job.finish(Outcome::Cancelled).unwrap();
    let finish = broker.next("finish");
    assert_eq!(
        (finish["job"].clone(), finish["outcome"].clone()),
        (copy["job"].clone(), json!("cancelled"))
    );
}

#[test]
fn a_retryable_failure_waits_for_retry_and_then_withdraws() {
    let broker = Broker::new();
    let publisher = Publisher::at_socket("dev.enzim.Files", broker.socket.clone()).unwrap();
    let job = publisher.start(Status::running("Downloading")).unwrap();
    job.set_retryable(true).unwrap();
    let (requests_tx, requests) = mpsc::channel();
    job.on_request(move |request| requests_tx.send(request).unwrap());
    let batch = broker.next("batch");
    let key = batch["works"][0]["job"].clone();
    assert_eq!(batch["works"][0]["retryable"], true);

    // Acknowledged, and still offered past the four-second completion linger.
    assert!(
        job.finish_and_wait(Outcome::Failed, Duration::from_millis(4500))
            .unwrap()
    );
    assert_eq!(broker.next("finish")["outcome"], "failed");
    broker.push.send(json!({"op":"retry", "job": key})).unwrap();
    // The fake broker writes queued frames when it next reads; a heartbeat-free
    // publisher may be idle, so nudge it with a fresh job.
    let next = publisher.start(Status::running("Downloading")).unwrap();
    assert_eq!(
        requests.recv_timeout(Duration::from_secs(8)).unwrap(),
        Request::Retry
    );
    assert!(job.retry_requested());
    assert_eq!(broker.next("remove")["job"], key);
    drop(next);
}

#[test]
fn dropping_a_retryable_failure_at_once_still_publishes_the_failure() {
    let broker = Broker::new();
    let publisher = Publisher::at_socket("dev.enzim.Files", broker.socket.clone()).unwrap();
    let job = publisher.start(Status::running("Downloading")).unwrap();
    job.set_retryable(true).unwrap();
    let first = broker.next("batch");
    let key = first["works"][0]["job"].clone();
    // The worker fails and returns at once, inside the command spacing.
    job.finish(Outcome::Failed).unwrap();
    drop(job);
    let mut seen = Vec::new();
    loop {
        let frame = broker
            .frames
            .recv_timeout(Duration::from_secs(8))
            .expect("the failure is published");
        let op = frame["op"].as_str().unwrap_or_default().to_owned();
        assert_ne!(
            op, "remove",
            "nothing is withdrawn before the failure is sent"
        );
        seen.push(frame.clone());
        if op == "finish" {
            assert_eq!(
                (frame["job"].clone(), frame["outcome"].clone()),
                (key, json!("failed"))
            );
            break;
        }
    }
    // The retry offer went away with the last handle, before the outcome.
    let offer = seen
        .iter()
        .rev()
        .find(|frame| frame["op"] == "batch")
        .expect("an updated batch");
    assert!(offer["works"][0].get("retryable").is_none());
    drop(publisher);
}
