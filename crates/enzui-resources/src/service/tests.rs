//! Service integration tests through the real core reducer.
//!
//! This file holds the shared imports and cross-family helpers (`png`, the
//! transport fakes, `pool`, `config`, `wait_until`, `wait_terminal`, and the
//! worker-thread probes). The individual test families were relocated to keep
//! every source file below the workspace's 2,500-line reviewability ceiling.
//! Per-concern sibling files under `tests/` are pulled back in with the
//! `include!` directives at the foot of this file. `include!` is textual, so
//! every relocated test keeps its exact `service::tests::…` path and shares this
//! module's scope — a pure relocation with no path or behaviour change.

use super::*;
use crate::http_cache::HttpCacheConfig;
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn png(seed: u8) -> Vec<u8> {
    let mut out = Vec::new();
    PngEncoder::new(&mut out)
        .write_image(
            &[seed, seed.wrapping_add(1), seed.wrapping_add(2), 255],
            1,
            1,
            ExtendedColorType::Rgba8,
        )
        .unwrap();
    out
}

fn pool(service: Result<ImageService, ServiceError>) -> ImageService {
    service.expect("worker pool must start in the test environment")
}

fn config() -> ServiceConfig {
    ServiceConfig {
        worker_threads: 2,
        decoded_cache_bytes: 32,
        // Disk cache off for service tests. These tests count transport calls,
        // and a real on-disk cache under the developer's `~/.cache` would both
        // pollute a user directory and make those counts depend on entries left
        // by a PREVIOUS test run -- the same URL would be served from disk and
        // the transport never entered. `http_cache` is covered by its own module
        // tests against private temporary directories.
        http_cache: HttpCacheConfig::DISABLED,
        ..ServiceConfig::default()
    }
}

fn wait_terminal(service: &mut ImageService, expected: usize) -> Vec<ServiceEvent> {
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut events = Vec::new();
    loop {
        events.extend(service.poll());
        let terminal = events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    ServiceEvent::Ready { .. }
                        | ServiceEvent::Failed { .. }
                        | ServiceEvent::Cancelled { .. }
                )
            })
            .count();
        if terminal >= expected {
            return events;
        }
        assert!(Instant::now() < deadline, "service events timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
}

// ---------------------------------------------------------------------------
// ---------------------------------------------------------------------------

include!("tests/pool_lifecycle.rs");
include!("tests/admission.rs");
include!("tests/lru.rs");
include!("tests/disk_cache.rs");
#[cfg(feature = "curl-transport")]
include!("tests/redirect_validators.rs");
