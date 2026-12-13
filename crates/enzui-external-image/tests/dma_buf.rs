//! DMA-BUF frames the driver allocated (through GBM on the render node) are
//! imported and drawn by the shared renderer: their pixels, scaled, clipped
//! and faded; several at once; a pool cycled without leaking descriptors;
//! and leases handed back only once nothing shows the frame.
//!
//! Skips (and says so) without a render node, GBM or an importing device.

#![allow(clippy::unwrap_used, reason = "a test")]

use enzui_external_image::{
    DmaBuf, ExternalFrame, Lease, Status, enz_external_image, imports_made, support,
};
use iced::advanced::renderer::Headless as _;
use iced::widget::column;
use iced::{Color, ContentFit, Element, Size, mouse};
use iced_test::runtime::user_interface::{Cache, UserInterface};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[path = "gbm/mod.rs"]
mod gbm;

use gbm::Gbm;

/// Red, green, blue and white quadrants, opaque, as B, G, R, A.
fn quadrants(width: u32, height: u32) -> impl Fn(u32, u32) -> [u8; 4] {
    move |x, y| match (x < width / 2, y < height / 2) {
        (true, true) => [0, 0, 255, 255],
        (false, true) => [0, 255, 0, 255],
        (true, false) => [255, 0, 0, 255],
        (false, false) => [255, 255, 255, 255],
    }
}

struct Screen {
    renderer: iced::Renderer,
    cache: Cache,
    size: Size,
}

impl Screen {
    fn new(size: Size) -> Option<Self> {
        let renderer = iced_test::futures::futures::executor::block_on(
            <iced::Renderer as iced::advanced::renderer::Headless>::new(
                iced::advanced::renderer::Settings::default(),
                Some("wgpu"),
            ),
        )?;
        Some(Self {
            renderer,
            cache: Cache::default(),
            size,
        })
    }

    /// Draws `view` and reads the frame back as RGBA rows.
    fn shot(&mut self, view: Element<'_, ()>) -> Vec<u8> {
        let mut ui = UserInterface::build(
            view,
            self.size,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        ui.draw(
            &mut self.renderer,
            &iced::Theme::Dark,
            &iced::advanced::renderer::Style {
                text_color: Color::WHITE,
            },
            mouse::Cursor::Unavailable,
        );
        self.cache = ui.into_cache();
        self.renderer.screenshot(
            Size::new(self.size.width as u32, self.size.height as u32),
            1.0,
            Color::BLACK,
        )
    }

    fn pixel(&self, shot: &[u8], x: u32, y: u32) -> [u8; 3] {
        let at = ((y * self.size.width as u32 + x) * 4) as usize;
        [shot[at], shot[at + 1], shot[at + 2]]
    }
}

/// The tests share the process's import counter and the GPU: one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

/// The importing renderer, a GBM device and what the renderer imports, or
/// `None` (after saying why) when this machine cannot run the test.
fn setup(size: Size) -> Option<(Screen, Gbm, enzui_external_image::Support)> {
    let Some(gbm) = Gbm::open() else {
        eprintln!("SKIPPED: no GBM render node");
        return None;
    };
    let Some(mut screen) = Screen::new(size) else {
        eprintln!("SKIPPED: no wgpu adapter");
        return None;
    };
    // The renderer reports what it imports once it has drawn an external
    // image; a one-pixel frame is enough.
    let probe = gbm.buffer(2, 2, None, u64::MAX, |_, _| [0; 4])?;
    let frame = ExternalFrame::new(probe, Lease::none());
    let _ = screen.shot(enz_external_image(&frame).into());
    match support() {
        Some(Some(support)) => Some((screen, gbm, support)),
        _ => {
            eprintln!("SKIPPED: the renderer's device does not import DMA-BUF");
            None
        }
    }
}

/// Open descriptors of this process.
fn descriptors() -> usize {
    std::fs::read_dir("/proc/self/fd").map_or(0, Iterator::count)
}
