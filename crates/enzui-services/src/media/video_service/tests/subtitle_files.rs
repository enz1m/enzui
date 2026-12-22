//! A subtitle file beside a video that has its own subtitle track.

use super::*;

#[test]
fn a_subtitle_file_never_stops_the_video() {
    gst::init().expect("GStreamer");
    let scratch = enzui_test_support::test_scratch::ScratchDir::new_restricted("subtitle-files");
    let good = scratch.join("good.srt");
    let cues = (0..10).map(|n| format!("{n}\n00:00:00,{n}00 --> 00:00:03,000\nHello\n\n"));
    std::fs::write(&good, cues.collect::<String>()).unwrap();
    let broken = scratch.join("broken.srt");
    std::fs::write(&broken, [0x9c, 0x01, 0xfe, 0x7f].repeat(512)).unwrap();
    let video = scratch.join("video.mkv");
    let pipeline = gst::parse::launch(&format!(
        "matroskamux name=mux ! filesink location={} \
         videotestsrc pattern=snow num-buffers=90 ! video/x-raw,width=640,height=480,framerate=30/1 ! vp8enc deadline=1 target-bitrate=8000000 ! queue ! mux. \
         audiotestsrc num-buffers=130 ! vorbisenc ! queue ! mux. \
         filesrc location={} ! subparse ! mux.",
        video.display(),
        good.display()
    ))
    .expect("video fixture encoders");
    pipeline.set_state(gst::State::Playing).expect("encode");
    let done = pipeline.bus().unwrap().timed_pop_filtered(
        gst::ClockTime::from_seconds(10),
        &[gst::MessageType::Eos, gst::MessageType::Error],
    );
    pipeline.set_state(gst::State::Null).expect("stop encoder");
    assert_eq!(done.map(|m| m.type_()), Some(gst::MessageType::Eos));

    let mut h = Harness {
        service: VideoService::new(VideoServiceConfig::default()).unwrap(),
        status: VideoStatus::default(),
        frame: None,
        frames: 0,
    };
    h.service.load(MediaSource::Local(video), quiet());
    h.until("the video", |h| {
        h.status.subtitle_tracks.len() == 1 && !h.status.loading
    });
    // The streams arrive in either order, so take the file several times.
    for _ in 0..5 {
        h.service.set_subtitle_file(Some(good.clone()));
        h.until("the subtitle file", |h| {
            assert_eq!(h.status.error, None);
            assert!(!h.status.subtitle_failed);
            h.status.subtitle_file.is_some() && h.status.subtitle_tracks.is_empty()
        });
        h.service.set_subtitle_file(None);
        h.until("the embedded track", |h| {
            h.status.subtitle_tracks.len() == 1
        });
    }
    for unusable in [broken, scratch.join("missing.srt")] {
        h.service.set_subtitle_file(Some(unusable));
        h.until("the video without the file", |h| {
            assert_eq!(h.status.error, None);
            h.status.subtitle_failed && h.status.subtitle_tracks.len() == 1
        });
        h.service.set_subtitle_file(None);
        h.until("the video reopened", |h| {
            !h.status.subtitle_failed && h.status.subtitle_tracks.len() == 1
        });
    }
}
