use super::{FramePresenter, ReadyFrame};
use enzui_core::media::Rgba8Frame;
use iced::Task;

/// One active image allocation and the newest pending frame.
/// Clear on source replacement; retired uploads retain admission until completion.
/// Deliver every returned task result, including after clear. Dropped or never
/// completed tasks keep admission occupied. Frame generations are caller-owned.
#[derive(Debug, Default)]
pub struct LatestFramePresenter {
    presenter: FramePresenter,
    in_flight: Option<u64>,
    pending: Option<Rgba8Frame>,
}

/// Whether a completion replaced the shown image and which pending allocation to run next.
#[derive(Debug)]
#[must_use = "run any next_upload task and deliver its completion"]
pub struct FrameHandover {
    /// Whether the completion replaced the shown image.
    pub accepted: bool,
    /// Allocation for the newest pending frame; run it and deliver its result.
    pub next_upload: Option<Task<ReadyFrame>>,
}

impl LatestFramePresenter {
    /// Start with no shown, uploading or pending frame.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Start empty and allocate in `window`'s renderer, the one that draws the
    /// frames; see [`FramePresenter::for_window`].
    #[must_use]
    pub fn for_window(window: iced::window::Id) -> Self {
        Self {
            presenter: FramePresenter::for_window(window),
            ..Self::default()
        }
    }

    /// Start one allocation or replace the pending pixel buffer.
    /// Run any returned task and deliver its completion to [`Self::ready`].
    pub fn offer(&mut self, frame: Rgba8Frame) -> Option<Task<ReadyFrame>> {
        if self.in_flight.is_some() {
            self.pending = Some(frame);
            None
        } else {
            Some(self.start(frame))
        }
    }

    fn start(&mut self, frame: Rgba8Frame) -> Task<ReadyFrame> {
        let task = self.presenter.offer(frame);
        self.in_flight = Some(self.presenter.latest);
        task
    }

    /// Accept a matching completion and admit the newest pending frame, even after clear.
    pub fn ready(&mut self, frame: ReadyFrame) -> FrameHandover {
        if self.in_flight != Some(frame.token) {
            return FrameHandover {
                accepted: false,
                next_upload: None,
            };
        }
        self.in_flight = None;
        let accepted = self.presenter.ready(frame);
        let next_upload = self.pending.take().map(|pending| self.start(pending));
        FrameHandover {
            accepted,
            next_upload,
        }
    }

    /// Clear shown/pending pixels and reject the active upload's presentation.
    /// Its completion must still be delivered to release admission and drain a new source.
    pub fn clear(&mut self) {
        self.pending = None;
        self.presenter.clear();
    }

    /// The shown image handle, retained while a newer upload is pending.
    #[must_use]
    pub fn handle(&self) -> Option<&iced::widget::image::Handle> {
        self.presenter.handle()
    }
    /// Dimensions of the shown frame in pixels.
    #[must_use]
    pub fn size(&self) -> Option<(u32, u32)> {
        self.presenter.size()
    }
    /// The shown RGBA pixels, suitable for saving the current frame.
    #[must_use]
    pub fn pixels(&self) -> Option<&[u8]> {
        self.presenter.pixels()
    }
}
