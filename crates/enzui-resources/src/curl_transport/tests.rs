//! Deterministic localhost tests for the real libcurl transport.

use super::*;
use std::sync::Arc;

fn request(url: &str, policy: UrlPolicy) -> RemoteRequest {
    RemoteRequest::checked(url, &policy).expect("test URL")
}

// ==== Conditional requests / HTTP 304 ========================================

/// HTTPS-only, public-only, with a chosen redirect bound: the default policy,
/// which is what the screening under test is for. `allow_private_network` is
/// deliberately false — flipping it on would disable the very check.
fn screening_policy(max_redirects: u32) -> UrlPolicy {
    UrlPolicy {
        max_redirects,
        ..UrlPolicy::DEFAULT
    }
}

mod transfers;
