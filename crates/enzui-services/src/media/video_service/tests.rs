//! The service against real GStreamer, on media each test encodes itself.

use super::*;
use gstreamer as gst;
use gstreamer::prelude::*;
use std::path::Path;
use std::time::Instant;

// Encoding failure returns None and skips the caller, including errors beyond missing encoders.
// Sparse cues leave gaps in which track switching must not stall playback.
struct Harness {
    service: VideoService,
    status: VideoStatus,
    frame: Option<Rgba8Frame>,
    frames: usize,
}

impl Harness {
    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let started = Instant::now();
        loop {
            let update = self.service.poll();
            if let Some(status) = update.status {
                self.status = status;
            }
            if let Some(frame) = update.frame {
                self.frames += 1;
                self.frame = Some(frame);
            }
            if done(self) {
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "timed out waiting for {what}; status {:#?}",
                self.status
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn quiet() -> LoadOptions {
    LoadOptions {
        muted: true,
        autoplay: false,
        ..LoadOptions::default()
    }
}

struct Scratch(PathBuf);

impl Scratch {
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

mod seek_outcomes;

mod remote_subtitles;

mod subtitle_files;
