//! MPRIS wire behavior on a private session bus.

#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::missing_assert_message,
    reason = "test failures report protocol observations"
)]

#[path = "../../enzui-core/tests/support/private_bus.rs"]
mod private_bus;

use enzui_services::media::mpris::zbus_transport::*;
use enzui_services::media::mpris::{NO_TRACK_ID, track_id};
use enzui_services::media::*;
use iced_futures::futures::StreamExt as _;
use private_bus::PrivateBus;
use std::collections::HashMap;
use std::time::Duration;
use zbus::zvariant::{ObjectPath, OwnedValue};

fn loaded() -> MediaState {
    let mut state = MediaState::new();
    let generation = state.replace_source(MediaSource::local("/private/track.wav"));
    assert!(state.apply(&MediaEvent {
        generation,
        kind: MediaEventKind::SourceReady {
            capabilities: Capabilities {
                seekable: true,
                has_audio: true,
                has_video: false
            },
            duration: Some(Duration::from_secs(100)),
        }
    }));
    state
}

fn apply(state: &mut MediaState, kind: MediaEventKind) {
    assert!(state.apply(&MediaEvent {
        generation: state.generation(),
        kind
    }));
}

async fn peer(bus: &PrivateBus) -> zbus::Connection {
    tokio::time::timeout(
        Duration::from_secs(3),
        zbus::connection::Builder::address(bus.address.as_str())
            .unwrap()
            .method_timeout(Duration::from_secs(3))
            .build(),
    )
    .await
    .unwrap()
    .unwrap()
}

async fn wire(peer: &zbus::Connection) -> zbus::MessageStream {
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .path(MPRIS_OBJECT_PATH)
        .unwrap()
        .build();
    zbus::MessageStream::for_match_rule(rule, peer, Some(64))
        .await
        .unwrap()
}

async fn publication(stream: &mut zbus::MessageStream) -> Vec<i64> {
    tokio::time::timeout(Duration::from_secs(4), async {
        let mut seeks = Vec::new();
        loop {
            let message = stream.next().await.unwrap().unwrap();
            let header = message.header();
            match header.member().map(zbus::names::MemberName::as_str) {
                Some("Seeked") => seeks.push(message.body().deserialize::<i64>().unwrap()),
                Some("PropertiesChanged") => {
                    let (interface, changed, invalidated): (
                        String,
                        HashMap<String, OwnedValue>,
                        Vec<String>,
                    ) = message.body().deserialize().unwrap();
                    assert_eq!(interface, MPRIS_PLAYER_INTERFACE);
                    for forbidden in ["Position", "CanControl"] {
                        assert!(
                            !changed.contains_key(forbidden),
                            "forbidden property signal: {changed:?}"
                        );
                        assert!(!invalidated.iter().any(|name| name == forbidden));
                    }
                    // The last property signal is a positive barrier for absent Seeked signals.
                    if changed.contains_key("CanGoPrevious") {
                        return seeks;
                    }
                }
                _ => {}
            }
        }
    })
    .await
    .expect("MPRIS publication deadline")
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}
