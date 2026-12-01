//! Client for the enzimOS local AI services, `org.enzimos.AI1`.
//!
//! Models run on the device; nothing is sent online and nothing is stored.
//! Inputs travel as sealed memfds or already-open files, never paths.
//!
//! ```no_run
//! # async fn demo(path: &std::path::Path) -> enzui_ai::Result<()> {
//! let file = std::fs::File::open(path)?;
//! let page = enzui_ai::ocr(enzui_ai::Image::from_file(&file)?).await?;
//! println!("{}", page.text);
//! # Ok(()) }
//! ```
//!
//! Use [`Client`] for options, progress and cancellation, and
//! [`control::Control`] for the Settings control interface. The contract is
//! in `interfaces/` (introspection XML and `API.md`).
//!
//! The client uses zbus on Tokio, like the rest of enzUI.

mod channel;
mod client;
pub mod control;
mod error;
mod input;
pub mod text;
mod types;
mod values;

pub use client::{
    BUS_NAME, CHANNEL_FD_ENV, Client, Event, OBJECT_PATH, Options, Pending, Progress,
};
pub use error::{ERROR_PREFIX, Error, Result};
pub use input::{Audio, Image, PixelFormat, read_fd, sealed_memfd};
pub use types::{
    Capabilities, Capability, Cutout, Detection, Detections, Embeddings, Label, Labels, ModelInfo,
    OcrLine, OcrPage, OcrWord, Rect, Segment, SpeechDone, State, Transcript, Translation, Voice,
    capability,
};
pub use values::Results;

/// The introspection XML of the public interfaces.
pub const INTERFACE_XML: &str = include_str!("../interfaces/org.enzimos.AI1.xml");
/// The introspection XML of the Settings control interface.
pub const CONTROL_INTERFACE_XML: &str = include_str!("../interfaces/org.enzimos.AI1.Control.xml");

/// Recognizes text in an image with default options over the session bus.
///
/// # Errors
/// The request's error.
pub async fn ocr(image: Image) -> Result<OcrPage> {
    Client::session()
        .await?
        .ocr(image, Options::new())
        .await?
        .result()
        .await
}

/// Embeds texts with default options over the session bus.
///
/// # Errors
/// The request's error.
pub async fn embed(texts: &[&str]) -> Result<Embeddings> {
    Client::session()
        .await?
        .embed_text(texts, Options::new())
        .await?
        .result()
        .await
}

/// Detects objects with default options over the session bus.
///
/// # Errors
/// The request's error.
pub async fn detect(image: Image) -> Result<Detections> {
    Client::session()
        .await?
        .detect(image, Options::new())
        .await?
        .result()
        .await
}

/// Labels an image with default options over the session bus.
///
/// # Errors
/// The request's error.
pub async fn labels(image: Image) -> Result<Labels> {
    Client::session()
        .await?
        .labels(image, Options::new())
        .await?
        .result()
        .await
}

/// Cuts out the subject (transparent PNG) over the session bus.
///
/// # Errors
/// The request's error.
pub async fn remove_background(image: Image) -> Result<Cutout> {
    Client::session()
        .await?
        .remove_background(image, Options::new())
        .await?
        .result()
        .await
}

/// Transcribes audio with default options over the session bus.
///
/// # Errors
/// The request's error.
pub async fn transcribe(audio: Audio) -> Result<Transcript> {
    Client::session()
        .await?
        .transcribe(audio, Options::new())
        .await?
        .result()
        .await
}

/// Translates one text into `target` over the session bus.
///
/// # Errors
/// The request's error.
pub async fn translate(text: &str, target: &str) -> Result<String> {
    let result = Client::session()
        .await?
        .translate(&[text], target, Options::new())
        .await?
        .result()
        .await?;
    result
        .translations
        .into_iter()
        .next()
        .ok_or_else(|| Error::Protocol("translation missing".into()))
}
