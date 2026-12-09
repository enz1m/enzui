use std::path::PathBuf;
use std::sync::Mutex;

use gst::prelude::*;
use gstreamer as gst;

use crate::media::{
    MediaSource,
    gst_worker::{PreparedSource, pipeline_uri},
};

pub(super) const STREAM_ADVANCED: &str = "enzui-audio-stream-advanced";

/// A local track that may follow the current stream.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalSuccessor {
    /// File to decode when the current stream drains.
    pub path: PathBuf,
    /// Queue occurrence identity returned with the transition event.
    pub occurrence: u64,
    /// Validated audio processing to use at the track boundary.
    pub effects: super::AudioEffects,
}

#[derive(Debug)]
enum Stage {
    Waiting(Option<LocalSuccessor>),
    Committed(LocalSuccessor),
    Arrived(LocalSuccessor),
}

#[derive(Debug)]
pub(super) struct Gapless {
    stage: Mutex<Stage>,
}

impl Gapless {
    pub(super) fn new(successor: Option<LocalSuccessor>) -> Self {
        Self {
            stage: Mutex::new(Stage::Waiting(successor)),
        }
    }

    pub(super) fn update(&self, desired: Option<LocalSuccessor>) -> bool {
        let mut stage = self
            .stage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match &mut *stage {
            Stage::Waiting(next) => {
                *next = desired;
                true
            }
            Stage::Committed(next) | Stage::Arrived(next) => {
                let Some(desired) = desired.filter(|desired| {
                    desired.path == next.path && desired.occurrence == next.occurrence
                }) else {
                    return false;
                };
                next.effects = desired.effects;
                true
            }
        }
    }

    pub(super) fn claim(&self, decoder: &gst::Element) {
        let uri = {
            let mut stage = self
                .stage
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let Stage::Waiting(Some(next)) = &*stage else {
                return;
            };
            let Ok(uri) = pipeline_uri(&PreparedSource::local(next.path.clone())) else {
                return;
            };
            *stage = Stage::Committed(next.clone());
            uri
        };
        decoder.set_property("uri", uri);
    }

    pub(super) fn committed_effects(&self) -> Option<super::AudioEffects> {
        let stage = self
            .stage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match &*stage {
            Stage::Committed(next) => Some(next.effects),
            _ => None,
        }
    }

    pub(super) fn advance(&self) -> Option<(MediaSource, u64)> {
        let mut stage = self
            .stage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Stage::Committed(next) = &*stage else {
            return None;
        };
        let result = (MediaSource::local(next.path.clone()), next.occurrence);
        *stage = Stage::Arrived(next.clone());
        Some(result)
    }

    pub(super) fn acknowledge(&self) {
        let mut stage = self
            .stage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if matches!(*stage, Stage::Arrived(_)) {
            *stage = Stage::Waiting(None);
        }
    }
}
