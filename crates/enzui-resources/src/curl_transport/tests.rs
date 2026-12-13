//! Deterministic localhost tests for the real libcurl transport.

use super::*;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

fn local_policy() -> UrlPolicy {
    UrlPolicy {
        allow_http: true,
        allow_private_network: true,
        max_redirects: 5,
    }
}

fn request(url: &str, policy: UrlPolicy) -> RemoteRequest {
    RemoteRequest::checked(url, &policy).expect("test URL")
}

fn read_request(stream: &mut TcpStream) {
    let mut data = Vec::new();
    let mut byte = [0u8; 1];
    while data.len() < 16 * 1024 {
        if stream.read_exact(&mut byte).is_err() {
            break;
        }
        data.push(byte[0]);
        if data.ends_with(b"\r\n\r\n") {
            break;
        }
    }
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
