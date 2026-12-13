//! Network playback shares the pipeline with an explicitly requested local subtitle source.

use super::*;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

struct Origin {
    address: std::net::SocketAddr,
    stopped: Arc<AtomicBool>,
    requests: Arc<AtomicUsize>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Origin {
    fn new(bytes: Vec<u8>) -> Self {
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).expect("origin");
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let stopped = Arc::new(AtomicBool::new(false));
        let requests = Arc::new(AtomicUsize::new(0));
        let stop = Arc::clone(&stopped);
        let count = Arc::clone(&requests);
        let worker = std::thread::spawn(move || {
            while !stop.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        stream
                            .set_read_timeout(Some(Duration::from_secs(1)))
                            .unwrap();
                        stream
                            .set_write_timeout(Some(Duration::from_secs(1)))
                            .unwrap();
                        let _ = serve(&mut stream, &bytes);
                        count.fetch_add(1, Ordering::Relaxed);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("accept: {error}"),
                }
            }
        });
        Self {
            address,
            stopped,
            requests,
            worker: Some(worker),
        }
    }
}

impl Drop for Origin {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        self.worker.take().unwrap().join().unwrap();
    }
}

fn serve(stream: &mut TcpStream, bytes: &[u8]) -> std::io::Result<()> {
    let mut headers = Vec::new();
    while !headers.ends_with(b"\r\n\r\n") && headers.len() < 16_384 {
        let mut byte = [0];
        stream.read_exact(&mut byte)?;
        headers.push(byte[0]);
    }
    let request = String::from_utf8_lossy(&headers);
    let range = request.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case("range").then_some(value.trim())
    });
    let start = range
        .and_then(|r| r.strip_prefix("bytes="))
        .and_then(|r| r.split_once('-'))
        .and_then(|(start, _)| start.parse::<usize>().ok())
        .unwrap_or(0);
    if start >= bytes.len() {
        write!(
            stream,
            "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )?;
        return Ok(());
    }
    let status = if range.is_some() {
        "206 Partial Content"
    } else {
        "200 OK"
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: video/x-matroska\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\n",
        bytes.len() - start
    )?;
    if range.is_some() {
        write!(
            stream,
            "Content-Range: bytes {start}-{}/{}\r\n",
            bytes.len() - 1,
            bytes.len()
        )?;
    }
    stream.write_all(b"\r\n")?;
    if !request.starts_with("HEAD ") {
        stream.write_all(&bytes[start..])?;
    }
    Ok(())
}

fn video_only(dir: &Scratch) -> PathBuf {
    video_only_frames(dir, 90)
}

fn video_only_frames(dir: &Scratch, frames: usize) -> PathBuf {
    gst::init().expect("GStreamer");
    let path = dir.path().join("silent.mkv");
    let pipeline = gst::parse::launch(&format!(
        "videotestsrc pattern=black num-buffers={frames} ! video/x-raw,width=320,height=240,framerate=30/1 ! vp8enc deadline=1 ! matroskamux ! filesink location={}", path.display()
    )).expect("video fixture encoders");
    pipeline.set_state(gst::State::Playing).expect("encode");
    let done = pipeline.bus().unwrap().timed_pop_filtered(
        gst::ClockTime::from_seconds(10),
        &[gst::MessageType::Eos, gst::MessageType::Error],
    );
    pipeline.set_state(gst::State::Null).expect("stop encoder");
    assert_eq!(
        done.map(|m| m.type_()),
        Some(gst::MessageType::Eos),
        "fixture must encode"
    );
    path
}

fn anonymous_files(directory: &Path) -> Vec<std::fs::Metadata> {
    use std::os::unix::fs::MetadataExt;
    std::fs::read_dir("/proc/self/fd")
        .unwrap()
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let target = std::fs::read_link(&path).ok()?;
            let metadata = path.metadata().ok()?;
            (target.starts_with(directory) && metadata.is_file() && metadata.nlink() == 0)
                .then_some(metadata)
        })
        .collect()
}

fn wait_storage_closed(directory: &Path) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !anonymous_files(directory).is_empty() {
        assert!(
            Instant::now() < deadline,
            "pipeline release must reclaim anonymous storage"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn disk_read_ahead_crash_leaves_no_named_media() {
    use enzui_core::url_policy::UrlPolicy;
    use enzui_test_support::test_scratch::ScratchDir;
    use std::process::{Command, Stdio};
    let policy = UrlPolicy {
        allow_http: true,
        allow_private_network: true,
        max_redirects: 0,
    };
    if let Some(directory) = std::env::var_os("ENZUI_READ_AHEAD_CRASH_FIXTURE") {
        let directory = PathBuf::from(directory);
        let mut h = Harness {
            service: VideoService::new_with_read_ahead_directory(
                VideoServiceConfig {
                    gate: MediaGate {
                        policy,
                        ..MediaGate::DEFAULT
                    },
                    disk_read_ahead: Some(DiskReadAhead {
                        capacity: 1024 * 1024,
                        min_free_bytes: 0,
                    }),
                    ..VideoServiceConfig::default()
                },
                directory.join("storage"),
            )
            .unwrap(),
            status: VideoStatus::default(),
            frame: None,
            frames: 0,
        };
        h.service.load(
            MediaSource::remote(
                &std::env::var("ENZUI_READ_AHEAD_CRASH_URI").unwrap(),
                &policy,
            )
            .unwrap(),
            quiet(),
        );
        h.until("crash fixture adoption", |h| {
            h.status.read_ahead.is_some() && h.frame.is_some()
        });
        assert!(!anonymous_files(&directory.join("storage")).is_empty());
        std::fs::write(directory.join("ready"), b"ready").unwrap();
        loop {
            std::thread::park_timeout(Duration::from_millis(100));
        }
    }
    let scratch = ScratchDir::new_restricted("disk-read-ahead-crash");
    let dir = Scratch(scratch.join("fixture"));
    std::fs::create_dir(dir.path()).unwrap();
    let video = video_only(&dir);
    let origin = Origin::new(std::fs::read(&video).unwrap());
    let storage = scratch.join("storage");
    let root = enzui_security::secure_dir::SecureRoot::open(&storage).unwrap();
    root.create_entry_private(std::ffi::OsStr::new("control"))
        .unwrap();
    let name = format!(
        "{}::disk_read_ahead_crash_leaves_no_named_media",
        module_path!().strip_prefix("enzui_services::").unwrap()
    );
    struct CrashProcess(std::process::Child);
    impl Drop for CrashProcess {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &name, "--nocapture"])
        .env("ENZUI_READ_AHEAD_CRASH_FIXTURE", scratch.path())
        .env(
            "ENZUI_READ_AHEAD_CRASH_URI",
            format!("http://{}/silent.mkv", origin.address),
        )
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(scratch.join("child-stderr.log")).unwrap())
        .spawn()
        .unwrap();
    let mut child = CrashProcess(child);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !scratch.join("ready").exists() {
        if child.0.try_wait().unwrap().is_some() || Instant::now() >= deadline {
            let _ = child.0.kill();
            let _ = child.0.wait();
            panic!(
                "crash fixture did not adopt storage: {}",
                std::fs::read_to_string(scratch.join("child-stderr.log")).unwrap()
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let descriptors = std::fs::read_dir(format!("/proc/{}/fd", child.0.id()))
        .unwrap()
        .filter_map(Result::ok)
        .filter_map(|entry| std::fs::read_link(entry.path()).ok())
        .filter(|path| path.starts_with(&storage))
        .count();
    assert!(
        descriptors >= 2,
        "Rust reservation and native duplicate must both be live"
    );
    assert_eq!(root.entry_names().unwrap().len(), 1);
    child.0.kill().unwrap();
    child.0.wait().unwrap();
    assert_eq!(
        root.entry_names().unwrap().len(),
        1,
        "abrupt death must leave no named media"
    );
    assert!(storage.join("control").exists());
}
