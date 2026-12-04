//! Typed results.
use crate::error::{Error, Result};
use crate::values::Results;
use std::collections::HashMap;
use std::os::fd::OwnedFd;

/// A rectangle in image pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
}

/// Capability ids.
pub mod capability {
    /// Text recognition.
    pub const OCR: &str = "ocr";
    /// Text embeddings.
    pub const EMBEDDINGS: &str = "embeddings";
    /// Writing Tools.
    pub const TEXT: &str = "text";
    /// Text to speech.
    pub const SPEECH: &str = "speech";
    /// Batch speech to text.
    pub const TRANSCRIPTION: &str = "transcription";
    /// Text translation.
    pub const TRANSLATION: &str = "translation";
    /// Object detection.
    pub const DETECT: &str = "vision.detect";
    /// Whole-image labels.
    pub const LABELS: &str = "vision.labels";
    /// Subject cutout.
    pub const REMOVE_BACKGROUND: &str = "image.remove-background";
    /// Objects selected by box or point prompts.
    pub const SEGMENT: &str = "image.segment";
}

/// Whether a capability can be used.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum State {
    /// Installed and usable.
    Ready,
    /// A model can be installed from Settings.
    Installable,
    /// Not available on this system.
    Unavailable,
    /// Turned off by the user.
    Disabled,
    /// This caller may not use it.
    Denied,
    /// A state this client version does not know.
    Other(String),
}

impl State {
    fn parse(s: &str) -> Self {
        match s {
            "ready" => Self::Ready,
            "installable" => Self::Installable,
            "unavailable" => Self::Unavailable,
            "disabled" => Self::Disabled,
            "denied" => Self::Denied,
            other => Self::Other(other.to_owned()),
        }
    }
}

/// The installed model behind a capability.
#[derive(Debug, Clone, Default)]
pub struct ModelInfo {
    /// Catalog or registry id.
    pub id: String,
    /// Display title.
    pub title: String,
    /// SPDX license id.
    pub license: String,
    /// Installed size in bytes.
    pub bytes: u64,
}

/// One capability in [`Capabilities`].
#[derive(Debug)]
pub struct Capability {
    /// Usability.
    pub state: State,
    /// Capability interface version.
    pub version: u32,
    /// BCP 47 tags of the installed model.
    pub languages: Vec<String>,
    /// `basic`, `standard` or `high`.
    pub quality: String,
    /// `fast`, `medium` or `slow`.
    pub speed: String,
    /// The installed model.
    pub model: Option<ModelInfo>,
    /// Download size when installable.
    pub download_bytes: Option<u64>,
    /// Limits (see API.md "Limits").
    pub limits: Results,
}

/// The reply of `Capabilities.GetCapabilities`, keyed by capability id.
pub type Capabilities = HashMap<String, Capability>;

pub(crate) fn capabilities(
    raw: HashMap<String, HashMap<String, zbus::zvariant::OwnedValue>>,
) -> Capabilities {
    raw.into_iter()
        .map(|(id, entry)| {
            let r = Results(entry);
            let model = r.dict("model").map(|m| ModelInfo {
                id: m.string("id").unwrap_or_default(),
                title: m.string("title").unwrap_or_default(),
                license: m.string("license").unwrap_or_default(),
                bytes: m.u64("bytes").unwrap_or(0),
            });
            let capability = Capability {
                state: State::parse(&r.string("state").unwrap_or_default()),
                version: r.u32("version").unwrap_or(1),
                languages: r.strings("languages"),
                quality: r.string("quality").unwrap_or_default(),
                speed: r.string("speed").unwrap_or_default(),
                model,
                download_bytes: r.u64("download_bytes"),
                limits: r.dict("limits").unwrap_or_default(),
            };
            (id, capability)
        })
        .collect()
}

/// A recognized word.
#[derive(Debug, Clone)]
pub struct OcrWord {
    /// Text.
    pub text: String,
    /// Box in image pixels.
    pub rect: Rect,
    /// Confidence on a scale from 0 to 1.
    pub confidence: f64,
}

/// A recognized line, in reading order.
#[derive(Debug, Clone)]
pub struct OcrLine {
    /// Text.
    pub text: String,
    /// Box in image pixels.
    pub rect: Rect,
    /// Confidence on a scale from 0 to 1.
    pub confidence: f64,
    /// Index of the paragraph containing the line.
    pub block: u32,
    /// Words, when requested with `level = words`.
    pub words: Vec<OcrWord>,
}

/// The result of OCR.
#[derive(Debug, Clone)]
pub struct OcrPage {
    /// All text in reading order; paragraphs separated by a blank line.
    pub text: String,
    /// Image width after EXIF orientation.
    pub width: u32,
    /// Image height after EXIF orientation.
    pub height: u32,
    /// Lines in reading order.
    pub lines: Vec<OcrLine>,
    /// Detected or assumed language.
    pub language: String,
    /// Model id.
    pub model: String,
}

pub(crate) fn ocr_page(r: Results) -> Result<OcrPage> {
    let lines = r
        .list("lines")
        .into_iter()
        .map(|l| OcrLine {
            text: l.string("text").unwrap_or_default(),
            rect: l.rect("box").unwrap_or_default(),
            confidence: l.f64("confidence").unwrap_or(0.0),
            block: l.u32("block").unwrap_or(0),
            words: l
                .list("words")
                .into_iter()
                .map(|w| OcrWord {
                    text: w.string("text").unwrap_or_default(),
                    rect: w.rect("box").unwrap_or_default(),
                    confidence: w.f64("confidence").unwrap_or(0.0),
                })
                .collect(),
        })
        .collect();
    Ok(OcrPage {
        text: r
            .string("text")
            .ok_or_else(|| Error::Protocol("OCR text missing".into()))?,
        width: r.u32("width").unwrap_or(0),
        height: r.u32("height").unwrap_or(0),
        lines,
        language: r.string("language").unwrap_or_default(),
        model: r.string("model").unwrap_or_default(),
    })
}

/// Text embeddings.
#[derive(Debug, Clone)]
pub struct Embeddings {
    /// Vector space id; vectors from different spaces are not comparable.
    pub space: String,
    /// Vector length.
    pub dimensions: usize,
    /// One L2-normalized vector per input text.
    pub vectors: Vec<Vec<f32>>,
    /// Which inputs were truncated to the model's limit.
    pub truncated: Vec<bool>,
}

pub(crate) fn embeddings(mut r: Results) -> Result<Embeddings> {
    let dimensions = r.u32("dimensions").unwrap_or(0) as usize;
    let count = r.u32("count").unwrap_or(0) as usize;
    let vectors = if let Some(fd) = r.take_fd("vectors_fd") {
        let bytes = crate::input::read_fd(fd)?;
        if dimensions == 0 || bytes.len() != count * dimensions * 4 {
            return Err(Error::Protocol("embedding buffer size mismatch".into()));
        }
        bytes
            .chunks_exact(dimensions * 4)
            .map(|row| {
                row.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| f32::from_le_bytes(*b))
                    .collect()
            })
            .collect()
    } else {
        match r.get("vectors") {
            Some(zbus::zvariant::Value::Array(rows)) => rows
                .iter()
                .map(|row| match row {
                    zbus::zvariant::Value::Array(values) => values
                        .iter()
                        .map(|v| match v {
                            zbus::zvariant::Value::F64(x) => Ok(*x as f32),
                            _ => Err(Error::Protocol("embedding value".into())),
                        })
                        .collect::<Result<Vec<f32>>>(),
                    _ => Err(Error::Protocol("embedding row".into())),
                })
                .collect::<Result<Vec<_>>>()?,
            _ => return Err(Error::Protocol("embeddings missing".into())),
        }
    };
    Ok(Embeddings {
        space: r.string("space").unwrap_or_default(),
        dimensions,
        truncated: r.bools("truncated"),
        vectors,
    })
}

/// A detected object.
#[derive(Debug, Clone)]
pub struct Detection {
    /// English label.
    pub label: String,
    /// Stable id within the vocabulary.
    pub label_id: String,
    /// Confidence on a scale from 0 to 1.
    pub confidence: f64,
    /// Box in image pixels.
    pub rect: Rect,
}

/// The result of `Vision.Detect`.
#[derive(Debug, Clone)]
pub struct Detections {
    /// Objects, highest confidence first.
    pub objects: Vec<Detection>,
    /// Label vocabulary id.
    pub vocabulary: String,
    /// Image width.
    pub width: u32,
    /// Image height.
    pub height: u32,
    /// Model id.
    pub model: String,
}

pub(crate) fn detections(r: Results) -> Result<Detections> {
    Ok(Detections {
        objects: r
            .list("objects")
            .into_iter()
            .map(|o| Detection {
                label: o.string("label").unwrap_or_default(),
                label_id: o.string("label_id").unwrap_or_default(),
                confidence: o.f64("confidence").unwrap_or(0.0),
                rect: o.rect("box").unwrap_or_default(),
            })
            .collect(),
        vocabulary: r.string("vocabulary").unwrap_or_default(),
        width: r.u32("width").unwrap_or(0),
        height: r.u32("height").unwrap_or(0),
        model: r.string("model").unwrap_or_default(),
    })
}

/// A whole-image label.
#[derive(Debug, Clone)]
pub struct Label {
    /// English label.
    pub label: String,
    /// Stable id within the vocabulary.
    pub label_id: String,
    /// Confidence on a scale from 0 to 1.
    pub confidence: f64,
}

/// The result of `Vision.Labels`.
#[derive(Debug, Clone)]
pub struct Labels {
    /// Labels, highest confidence first.
    pub labels: Vec<Label>,
    /// Label vocabulary id.
    pub vocabulary: String,
    /// Model id.
    pub model: String,
}

pub(crate) fn labels(r: Results) -> Result<Labels> {
    Ok(Labels {
        labels: r
            .list("labels")
            .into_iter()
            .map(|o| Label {
                label: o.string("label").unwrap_or_default(),
                label_id: o.string("label_id").unwrap_or_default(),
                confidence: o.f64("confidence").unwrap_or(0.0),
            })
            .collect(),
        vocabulary: r.string("vocabulary").unwrap_or_default(),
        model: r.string("model").unwrap_or_default(),
    })
}

/// The result of `Image.RemoveBackground`.
#[derive(Debug)]
pub struct Cutout {
    /// Sealed memfd with an RGBA PNG on a transparent background.
    pub cutout: Option<OwnedFd>,
    /// Sealed memfd with an 8-bit grey PNG alpha matte.
    pub mask: Option<OwnedFd>,
    /// Subject bounding box (all zero when no subject was found).
    pub subject: Rect,
    /// Image width.
    pub width: u32,
    /// Image height.
    pub height: u32,
    /// Model id.
    pub model: String,
}

impl Cutout {
    /// Reads the cutout PNG bytes.
    ///
    /// # Errors
    /// Fails when no cutout was requested or on I/O errors.
    pub fn cutout_png(&mut self) -> std::io::Result<Vec<u8>> {
        crate::input::read_fd(
            self.cutout
                .take()
                .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?,
        )
    }

    /// Reads the mask PNG bytes.
    ///
    /// # Errors
    /// Fails when no mask was requested or on I/O errors.
    pub fn mask_png(&mut self) -> std::io::Result<Vec<u8>> {
        crate::input::read_fd(
            self.mask
                .take()
                .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?,
        )
    }
}

/// The result of `Image.Segment`.
#[derive(Debug)]
pub struct Selection {
    /// Sealed memfd with an 8-bit grey PNG mask at the full image size.
    pub mask: Option<OwnedFd>,
    /// Bounding box of the mask (all zero when nothing was selected).
    pub bounds: Rect,
    /// Image width.
    pub width: u32,
    /// Image height.
    pub height: u32,
    /// Model id.
    pub model: String,
}

impl Selection {
    /// Reads the mask PNG bytes.
    ///
    /// # Errors
    /// Fails when the mask was already read or on I/O errors.
    pub fn mask_png(&mut self) -> std::io::Result<Vec<u8>> {
        crate::input::read_fd(
            self.mask
                .take()
                .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?,
        )
    }
}

pub(crate) fn selection(mut r: Results) -> Result<Selection> {
    Ok(Selection {
        mask: r.take_fd("mask"),
        bounds: r.rect("box").unwrap_or_default(),
        width: r.u32("width").unwrap_or(0),
        height: r.u32("height").unwrap_or(0),
        model: r.string("model").unwrap_or_default(),
    })
}

pub(crate) fn cutout(mut r: Results) -> Result<Cutout> {
    Ok(Cutout {
        cutout: r.take_fd("cutout"),
        mask: r.take_fd("mask"),
        subject: r.rect("box").unwrap_or_default(),
        width: r.u32("width").unwrap_or(0),
        height: r.u32("height").unwrap_or(0),
        model: r.string("model").unwrap_or_default(),
    })
}

/// A timed transcript segment.
#[derive(Debug, Clone)]
pub struct Segment {
    /// Start in milliseconds.
    pub start_ms: u32,
    /// End in milliseconds.
    pub end_ms: u32,
    /// Text.
    pub text: String,
}

/// The result of `Transcription.Transcribe`.
#[derive(Debug, Clone)]
pub struct Transcript {
    /// Text.
    pub text: String,
    /// Language reported by the service.
    pub language: String,
    /// Segments, when requested.
    pub segments: Vec<Segment>,
    /// Model id.
    pub model: String,
}

pub(crate) fn transcript(r: Results) -> Result<Transcript> {
    Ok(Transcript {
        text: r
            .string("text")
            .ok_or_else(|| Error::Protocol("transcript missing".into()))?,
        language: r.string("language").unwrap_or_default(),
        segments: r
            .list("segments")
            .into_iter()
            .map(|s| Segment {
                start_ms: s.u32("start_ms").unwrap_or(0),
                end_ms: s.u32("end_ms").unwrap_or(0),
                text: s.string("text").unwrap_or_default(),
            })
            .collect(),
        model: r.string("model").unwrap_or_default(),
    })
}

/// The result of `Translation.Translate`.
#[derive(Debug, Clone)]
pub struct Translation {
    /// Translations in input order.
    pub translations: Vec<String>,
    /// Source language.
    pub source: String,
    /// Target language.
    pub target: String,
    /// Model id.
    pub model: String,
}

pub(crate) fn translation(r: Results) -> Result<Translation> {
    Ok(Translation {
        translations: r.strings("translations"),
        source: r.string("source").unwrap_or_default(),
        target: r.string("target").unwrap_or_default(),
        model: r.string("model").unwrap_or_default(),
    })
}

/// The final result of `Speech.Synthesize`.
#[derive(Debug, Clone)]
pub struct SpeechDone {
    /// PCM sample rate in Hz.
    pub sample_rate: u32,
    /// Duration of the synthesized audio.
    pub duration_ms: u32,
    /// Voice id.
    pub voice: String,
    /// Model id.
    pub model: String,
}

pub(crate) fn speech_done(r: Results) -> Result<SpeechDone> {
    Ok(SpeechDone {
        sample_rate: r.u32("sample_rate").unwrap_or(24_000),
        duration_ms: r.u32("duration_ms").unwrap_or(0),
        voice: r.string("voice").unwrap_or_default(),
        model: r.string("model").unwrap_or_default(),
    })
}

/// A voice from `Speech.ListVoices`.
#[derive(Debug, Clone)]
pub struct Voice {
    /// Voice id.
    pub id: String,
    /// Display title.
    pub title: String,
    /// BCP 47 tag.
    pub language: String,
    /// Installed.
    pub installed: bool,
    /// PCM sample rate in Hz.
    pub sample_rate: u32,
}

pub(crate) fn voice(r: &Results) -> Voice {
    Voice {
        id: r.string("id").unwrap_or_default(),
        title: r.string("title").unwrap_or_default(),
        language: r.string("language").unwrap_or_default(),
        installed: r.bool("installed").unwrap_or(false),
        sample_rate: r.u32("sample_rate").unwrap_or(24_000),
    }
}
