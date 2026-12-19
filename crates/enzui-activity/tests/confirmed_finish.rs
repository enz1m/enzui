#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::missing_panics_doc,
    clippy::missing_assert_message,
    reason = "a test crate reports by panicking, and none of it is public API"
)]

use enzui_activity::{Outcome, Publisher, Status, Visibility};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// How the fake broker misbehaves.
#[derive(Clone, Copy, Default)]
struct Faults {
    /// The socket appears only after this long.
    bind_after: Duration,
    /// Ready comes this long after publish.
    ready_after: Duration,
    /// The first finish is never acknowledged and its connection is dropped.
    stall_first_finish: bool,
}

/// A broker on its own socket; every received command is reported as
/// `(connection, command)`.
fn broker(faults: Faults) -> (tempfile::TempDir, PathBuf, mpsc::Receiver<(u32, Value)>) {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("service.sock");
    let path = socket.clone();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        thread::sleep(faults.bind_after);
        let listener = UnixListener::bind(&path).unwrap();
        let mut stalled = !faults.stall_first_finish;
        for (connection, stream) in (1..).zip(listener.incoming()) {
            let Ok(stream) = stream else { return };
            let mut writer = stream.try_clone().unwrap();
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                let command: Value = serde_json::from_str(&line).unwrap();
                if tx.send((connection, command.clone())).is_err() {
                    return;
                }
                let reply = match command["op"].as_str() {
                    Some("publish") => {
                        thread::sleep(faults.ready_after);
                        json!({"op":"ready","version":1,"lease_ms":90000,"heartbeat_ms":30000,"rate_per_second":4,"burst":8})
                    }
                    Some("finish") if !stalled => {
                        stalled = true;
                        // Longer than the publisher waits for an answer.
                        thread::sleep(Duration::from_secs(3));
                        break;
                    }
                    _ => json!({"op":"ack","revision":1,"changed":true}),
                };
                if writeln!(writer, "{reply}").is_err() {
                    break;
                }
            }
        }
    });
    (directory, socket, rx)
}

fn finishes(commands: &mpsc::Receiver<(u32, Value)>) -> Vec<(u32, Value)> {
    commands
        .try_iter()
        .filter(|(_, command)| command["op"] == "finish")
        .collect()
}

fn finish_at_once(socket: PathBuf, outcome: Outcome) -> bool {
    let publisher = Publisher::at_socket("dev.enzim.Test", socket).unwrap();
    let job = publisher
        .start_with_visibility(Status::running("Downloading"), Visibility::Always)
        .unwrap();
    job.finish_and_wait(outcome, Duration::from_secs(20))
        .unwrap()
}

#[test]
fn an_outcome_finished_before_ready_is_still_shown() {
    let (_dir, socket, commands) = broker(Faults {
        ready_after: Duration::from_millis(800),
        ..Faults::default()
    });
    assert!(finish_at_once(socket, Outcome::Failed));
    let sent: Vec<_> = commands.try_iter().map(|(_, c)| c["op"].clone()).collect();
    assert_eq!(sent, [json!("publish"), json!("batch"), json!("finish")]);
}

#[test]
fn an_outcome_waits_for_a_broker_that_starts_later() {
    let (_dir, socket, commands) = broker(Faults {
        bind_after: Duration::from_millis(1500),
        ..Faults::default()
    });
    assert!(finish_at_once(socket, Outcome::Failed));
    let finished = finishes(&commands);
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].1["outcome"], "failed");
}

#[test]
fn an_unacknowledged_finish_is_sent_again_on_the_next_connection() {
    let (_dir, socket, commands) = broker(Faults {
        stall_first_finish: true,
        ..Faults::default()
    });
    assert!(finish_at_once(socket, Outcome::Succeeded));
    let finished = finishes(&commands);
    assert_eq!(finished.len(), 2);
    assert!(
        finished[1].0 > finished[0].0,
        "the retry uses a new connection"
    );
}

#[test]
fn without_a_broker_the_wait_ends_unacknowledged() {
    let directory = tempfile::tempdir().unwrap();
    let publisher =
        Publisher::at_socket("dev.enzim.Test", directory.path().join("absent.sock")).unwrap();
    let job = publisher
        .start_with_visibility(Status::running("Downloading"), Visibility::Always)
        .unwrap();
    assert!(
        !job.finish_and_wait(Outcome::Failed, Duration::from_millis(600))
            .unwrap()
    );
}
