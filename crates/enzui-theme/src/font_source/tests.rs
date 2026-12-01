use super::*;
use crate::EnzTheme;

fn named(name: &str) -> FontFamily {
    FontFamily::Named(name.to_owned())
}

#[test]
fn an_initial_read_reaches_the_theme_catalog() {
    let mut feed =
        DesktopFontFeed::with_backend(Arc::new(ScriptedFontBackend::new("initial", Vec::new())));
    assert_eq!(feed.status(), &FontFeedStatus::AwaitingFirstRead);

    let changed = feed.update(FontPreferenceEvent::Initial(FontPreferenceRead::Delivered(
        DesktopFontPreferences::new()
            .with(FontRole::Ui, "Adwaita Sans 11")
            .with(FontRole::Document, "Adwaita Sans 12")
            .with(FontRole::Monospace, "Adwaita Mono 11"),
    )));
    assert!(
        changed,
        "the first delivery changes the effective precedence"
    );
    assert_eq!(
        feed.status(),
        &FontFeedStatus::Delivered {
            malformed: Vec::new()
        }
    );

    let mut theme = EnzTheme::dark();
    let _task: Task<()> = feed.sync_theme(&mut theme);
    assert_eq!(
        theme.font_catalog.family(FontRole::Ui),
        &named("Adwaita Sans")
    );
    assert_eq!(
        theme.font_catalog.family(FontRole::Monospace),
        &named("Adwaita Mono")
    );
}

/// Blocks until its timeout or its cancellation handle fires, or reports a
/// change after `changes_after`.
struct FixtureSignals {
    seen: Arc<Mutex<Vec<Duration>>>,
    changes_after: Option<Duration>,
}

impl FontPreferenceSignals for FixtureSignals {
    fn wait_for_change(&mut self, timeout: Duration) -> FontSignal {
        self.seen.lock().unwrap().push(timeout);
        std::thread::sleep(timeout);
        FontSignal::Idle
    }

    fn wait_for_change_until_cancelled(
        &mut self,
        timeout: Duration,
        _slice: Duration,
        cancel: &SignalCancel,
    ) -> FontSignal {
        self.seen.lock().unwrap().push(timeout);
        let started = std::time::Instant::now();
        while started.elapsed() < timeout {
            if self
                .changes_after
                .is_some_and(|after| started.elapsed() >= after)
            {
                return FontSignal::Changed;
            }
            if cancel.is_cancelled() {
                return FontSignal::Idle;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        FontSignal::Idle
    }
}

fn fallback_fixture(
    primary_changes_after: Option<Duration>,
    secondary_changes_after: Option<Duration>,
) -> (FallbackFontSignals, [Arc<Mutex<Vec<Duration>>>; 2]) {
    let seen = [Arc::default(), Arc::default()];
    let signals = FallbackFontSignals {
        primary: Box::new(FixtureSignals {
            seen: Arc::clone(&seen[0]),
            changes_after: primary_changes_after,
        }),
        secondary: Box::new(FixtureSignals {
            seen: Arc::clone(&seen[1]),
            changes_after: secondary_changes_after,
        }),
    };
    (signals, seen)
}

#[test]
fn a_fallback_wait_ends_on_either_source_or_cancellation() {
    let long = Duration::from_secs(30);
    for (primary, secondary) in [
        (Some(Duration::from_millis(20)), None),
        (None, Some(Duration::from_millis(20))),
    ] {
        let (mut signals, seen) = fallback_fixture(primary, secondary);
        let started = std::time::Instant::now();
        assert_eq!(
            signals.wait_for_change_until_cancelled(
                long,
                DEFAULT_FONT_POLL_INTERVAL,
                &SignalCancel::default()
            ),
            FontSignal::Changed
        );
        assert!(started.elapsed() < Duration::from_secs(2));
        for seen in seen {
            assert_eq!(
                *seen.lock().unwrap(),
                vec![long],
                "each source waits the full timeout"
            );
        }
    }

    let (mut signals, _) = fallback_fixture(None, None);
    let cancel = SignalCancel::default();
    let canceller = {
        let cancel = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            cancel.cancel();
        })
    };
    let started = std::time::Instant::now();
    assert_eq!(
        signals.wait_for_change_until_cancelled(long, DEFAULT_FONT_POLL_INTERVAL, &cancel),
        FontSignal::Idle
    );
    assert!(started.elapsed() < Duration::from_secs(2));
    canceller.join().unwrap();
    assert!(
        cancel.lock().children.is_empty(),
        "finished waits release their handles"
    );
}
