//! Bounded latest-frame planning for media generations.
//!
//! Source replacement keeps the displayed frame while discarding queued work from older generations.

use crate::frame_plan;
use crate::media::Generation;

/// A bounded latest-frame plan keyed by media [`Generation`].
pub type FramePlan = frame_plan::FramePlan<Generation>;

/// The verdict of offering a frame to a media [`FramePlan`].
pub type FrameVerdict = frame_plan::FrameVerdict<Generation>;

pub use crate::frame_plan::{FrameBounds, FrameSeq};
