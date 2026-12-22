//! Plain-text subtitle cleanup; styled ASS streams remain owned by libass.

use gstreamer as gst;
use gstreamer::prelude::*;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

#[derive(Clone, Default)]
pub(super) struct Layout(Arc<Mutex<Placement>>);

#[derive(Clone, Copy, Default)]
struct Placement {
    viewport: Option<(u32, u32)>,
    bottom: u32,
}

fn is_text_overlay(element: &gst::Element) -> bool {
    element
        .factory()
        .is_some_and(|factory| factory.name() == "textoverlay")
}

impl Layout {
    pub(super) fn update(
        &self,
        viewport: Option<(u32, u32)>,
        bottom: u32,
        playbin: Option<&gst::Element>,
    ) {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Placement { viewport, bottom };
        if let Some(bin) = playbin.and_then(|element| element.downcast_ref::<gst::Bin>()) {
            for element in bin
                .iterate_recurse()
                .into_iter()
                .flatten()
                .filter(is_text_overlay)
            {
                if let Some(caps) = element
                    .static_pad("video_sink")
                    .and_then(|pad| pad.current_caps())
                {
                    self.apply(&element, &caps);
                }
            }
        }
    }

    fn apply(&self, overlay: &gst::Element, caps: &gst::CapsRef) {
        let placement = *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some((size, _)) = super::pipeline::video_info(&caps.to_owned()) else {
            return;
        };
        overlay.set_property_from_str(
            "valignment",
            if placement.bottom == 0 {
                "baseline"
            } else {
                "bottom"
            },
        );
        overlay.set_property("ypad", placement.padding(size));
    }
}

impl Placement {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "padding is clamped to a nonnegative half-height that fits i32"
    )]
    fn padding(self, (width, height): (u32, u32)) -> i32 {
        let Some((viewport_width, viewport_height)) = self.viewport else {
            return 25;
        };
        if self.bottom == 0
            || width == 0
            || height == 0
            || viewport_width == 0
            || viewport_height == 0
        {
            return 25;
        }
        let scale = (f64::from(viewport_width) / f64::from(width))
            .min(f64::from(viewport_height) / f64::from(height));
        let letterbox = (f64::from(viewport_height) - f64::from(height) * scale) / 2.0;
        ((f64::from(self.bottom) - letterbox).max(0.0) / scale)
            .ceil()
            .clamp(
                25.0_f64.min(f64::from(height) / 2.0),
                f64::from(height) / 2.0,
            ) as i32
    }
}

// Keep the text pad connected while muted: sparse streams can block playsink during pad changes.
#[derive(Clone, Default)]
pub(super) struct Silence(Arc<AtomicBool>);

impl Silence {
    pub(super) fn set(&self, silent: bool, playbin: &gst::Element) {
        self.0.store(silent, Ordering::Relaxed);
        if let Some(bin) = playbin.downcast_ref::<gst::Bin>() {
            for overlay in bin
                .iterate_recurse()
                .into_iter()
                .flatten()
                .filter(|element| {
                    element
                        .factory()
                        .is_some_and(|factory| factory.name() == "subtitleoverlay")
                })
            {
                overlay.set_property("silent", silent);
            }
        }
    }
}

fn is_output_queue(element: &gst::Element) -> bool {
    let made_by = |element: &gst::Element, name| {
        element
            .factory()
            .is_some_and(|factory| factory.name() == name)
    };
    made_by(element, "multiqueue")
        && element
            .parent()
            .and_downcast::<gst::Element>()
            .is_some_and(|parent| made_by(&parent, "decodebin3"))
}

/// Holds a subtitle file back until every stream of the video has arrived.
///
/// decodebin3 never outputs a file whose stream overtakes one of the video's, and the
/// pipeline then waits for the subtitles forever. It also drops a file whose first cue
/// arrives before the video's own subtitles have given up their output.
#[derive(Clone, Default)]
pub(super) struct FileHold(Arc<(Mutex<Held>, Condvar)>);

#[derive(Default)]
struct Held {
    released: bool,
    closed: bool,
    expected: Option<usize>,
    arrived: HashSet<String>,
}

impl FileHold {
    const LIMIT: Duration = Duration::from_secs(1);
    /// The video's subtitles stay busy while the sound and picture outputs start.
    const OUTPUT_LIMIT: Duration = Duration::from_secs(5);

    pub(super) fn install(&self, playbin: &gst::Element, uri: String) {
        let hold = self.clone();
        playbin.connect("source-setup", false, move |values| {
            let playbin = values.first()?.get::<gst::Bin>().ok()?;
            let source = values.get(1)?.get::<gst::Element>().ok()?;
            if super::worker::requested_subtitle_source(&source, Some(&uri)) {
                hold.hold(&source.static_pad("src")?);
                for queue in playbin.iterate_recurse().into_iter().flatten() {
                    if is_output_queue(&queue) {
                        for pad in queue.pads() {
                            hold.watch(&pad);
                        }
                        let hold = hold.clone();
                        queue.connect_pad_added(move |_, pad| hold.watch(pad));
                    }
                }
            }
            None
        });
    }

    fn hold(&self, pad: &gst::Pad) {
        let hold = self.clone();
        pad.add_probe(gst::PadProbeType::BUFFER, move |_, _| {
            let ended = &hold.0.1;
            // A slow video may take long to name its streams; the open timeout covers that.
            let held = ended
                .wait_while(hold.lock(), |held| {
                    !held.released && held.expected.is_none()
                })
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let held = ended.wait_timeout_while(held, Self::LIMIT, |held| !held.released);
            drop(held);
            hold.update(|held| held.released = true);
            gst::PadProbeReturn::Remove
        });
    }

    fn wait_for_output(&self, pad: &gst::Pad) {
        let hold = self.clone();
        pad.add_probe(gst::PadProbeType::BUFFER, move |pad, _| {
            if let Some(output) = pad.iterate_internal_links().into_iter().flatten().next() {
                let linked = hold.clone();
                let signal = output.connect_linked(move |_, _| linked.update(|_| {}));
                let held = hold
                    .0
                    .1
                    .wait_timeout_while(hold.lock(), Self::OUTPUT_LIMIT, |held| {
                        !held.closed && !output.is_linked()
                    });
                drop(held);
                output.disconnect(signal);
            }
            gst::PadProbeReturn::Remove
        });
    }

    fn watch(&self, pad: &gst::Pad) {
        if pad.direction() != gst::PadDirection::Src {
            // Only the file reaches the queue after its release.
            if self.lock().released {
                self.wait_for_output(pad);
            }
            return;
        }
        let hold = self.clone();
        pad.add_probe(gst::PadProbeType::EVENT_DOWNSTREAM, move |_, info| {
            if let Some(gst::PadProbeData::Event(event)) = &info.data
                && let gst::EventView::StreamStart(start) = event.view()
            {
                hold.update(|held| {
                    held.arrived.insert(start.stream_id().to_owned());
                });
            }
            gst::PadProbeReturn::Ok
        });
    }

    pub(super) fn expect(&self, streams: usize) {
        self.update(|held| held.expected = Some(streams));
    }

    pub(super) fn release(&self) {
        self.update(|held| {
            held.released = true;
            held.closed = true;
        });
    }

    fn update(&self, change: impl FnOnce(&mut Held)) {
        let mut held = self.lock();
        change(&mut held);
        held.released |= held
            .expected
            .is_some_and(|expected| held.arrived.len() >= expected);
        self.0.1.notify_all();
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Held> {
        self.0
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

pub(super) fn install(playbin: &gst::Element, layout: Layout, silence: Silence) {
    playbin.connect("deep-element-added", false, move |values| {
        if let Some(element) = values
            .get(2)
            .and_then(|value| value.get::<gst::Element>().ok())
            && element
                .factory()
                .is_some_and(|factory| factory.name() == "subtitleoverlay")
        {
            element.set_property("silent", silence.0.load(Ordering::Relaxed));
        }
        if let Some(element) = values
            .get(2)
            .and_then(|value| value.get::<gst::Element>().ok())
            && is_text_overlay(&element)
            && let Some(pad) = element.static_pad("video_sink")
        {
            let overlay = element.downgrade();
            let layout = layout.clone();
            pad.add_probe(gst::PadProbeType::EVENT_DOWNSTREAM, move |_, info| {
                if let Some(gst::PadProbeData::Event(event)) = &info.data
                    && let gst::EventView::Caps(caps) = event.view()
                    && let Some(overlay) = overlay.upgrade()
                {
                    layout.apply(&overlay, caps.caps());
                }
                gst::PadProbeReturn::Ok
            });
        }
        if let Some(element) = values
            .get(2)
            .and_then(|value| value.get::<gst::Element>().ok())
            && element
                .factory()
                .is_some_and(|factory| factory.name() == "subtitleoverlay")
            && let Some(pad) = element.static_pad("subtitle_sink")
        {
            pad.add_probe(gst::PadProbeType::BUFFER, |pad, info| {
                let text_caps = pad.current_caps().is_some_and(|caps| {
                    caps.structure(0)
                        .is_some_and(|structure| structure.name() == "text/x-raw")
                });
                if !text_caps {
                    return gst::PadProbeReturn::Ok;
                }
                if let Some(gst::PadProbeData::Buffer(buffer)) = info.data.as_mut() {
                    let cleaned = buffer.map_readable().ok().and_then(|map| {
                        (map.len() <= 256 * 1024)
                            .then(|| std::str::from_utf8(&map).ok().and_then(cleanup))
                            .flatten()
                    });
                    if let Some(cleaned) = cleaned {
                        let buffer = buffer.make_mut();
                        buffer.remove_all_memory();
                        buffer.append_memory(gst::Memory::from_mut_slice(cleaned.into_bytes()));
                    }
                }
                gst::PadProbeReturn::Ok
            });
        }
        None
    });
}

fn cleanup(text: &str) -> Option<String> {
    if !text.contains('\\') {
        return None;
    }
    let mut remaining = text;
    let mut output = String::with_capacity(text.len());
    while !remaining.is_empty() {
        if remaining.starts_with("{\\")
            && let Some(end) = remaining.find('}')
        {
            remaining = remaining.get(end + 1..)?;
            continue;
        }
        if let Some(tail) = remaining.strip_prefix("\\an")
            && tail
                .as_bytes()
                .first()
                .is_some_and(|byte| (b'1'..=b'9').contains(byte))
            && !tail.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
        {
            remaining = tail.get(1..)?;
            continue;
        }
        let (replacement, consumed) =
            if remaining.starts_with("\\N") || remaining.starts_with("\\n") {
                ('\n', 2)
            } else if remaining.starts_with("\\h") {
                ('\u{a0}', 2)
            } else {
                let character = remaining.chars().next()?;
                (character, character.len_utf8())
            };
        output.push(replacement);
        remaining = remaining.get(consumed..)?;
    }
    (output != text).then_some(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_cues_hide_ass_commands_without_losing_markup_or_unicode() {
        for (source, expected) in [
            (r"{\an8}<i>Héllo</i>\Nworld", "<i>Héllo</i>\nworld"),
            (r"\an8Hello", "Hello"),
            (r"{\pos(40,80)\b1}Title\htext", "Title\u{a0}text"),
        ] {
            assert_eq!(cleanup(source).as_deref(), Some(expected));
        }
        for unchanged in [
            r"A {normal} cue",
            r"C:\Video\film.mkv",
            r"\an80 remains literal",
            "plain",
        ] {
            assert_eq!(cleanup(unchanged), None);
        }
    }
}
