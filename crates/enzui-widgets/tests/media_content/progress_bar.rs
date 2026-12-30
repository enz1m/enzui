//! A progress bar that waits for its first value shows that work runs.

use enzui_widgets::gauge::Sampled;
use enzui_widgets::progress_bar::enz_progress_bar_sampled;
use iced::advanced::renderer::Headless;
use iced::time::{Duration, Instant};
use iced::{Color, Element, Event, Size, window};
use iced_test::runtime::user_interface::{Cache, UserInterface};

const WIDTH: usize = 200;
const GREEN: Color = Color::from_rgb(0.0, 1.0, 0.0);

/// The columns filled in each frame, a fifth of a second apart.
fn filled(sample: Sampled<f32>, busy: bool) -> Vec<Vec<usize>> {
    let mut renderer = iced_test::futures::futures::executor::block_on(
        <iced_test::renderer::Renderer as Headless>::new(
            iced::advanced::renderer::Settings::default(),
            std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
        ),
    )
    .expect("headless renderer");
    let start = Instant::now();
    let mut cache = Cache::default();
    (0..5)
        .map(|frame| {
            let bar: Element<'static, ()> = enz_progress_bar_sampled(sample)
                .fill_color(GREEN)
                .busy(busy)
                .into_element();
            let size = Size::new(WIDTH as f32, 10.0);
            let mut ui = UserInterface::build(bar, size, std::mem::take(&mut cache), &mut renderer);
            let _ = ui.update(
                &window::Headless,
                &iced_test::core::shell::Waker::noop(),
                &[Event::Window(window::Event::RedrawRequested(
                    start + Duration::from_millis(200) * frame,
                ))],
                iced::mouse::Cursor::Unavailable,
                &mut renderer,
                &mut iced::advanced::shell::Bus::new(),
            );
            ui.draw(
                &mut renderer,
                &enzui_theme::EnzTheme::light().iced_theme(),
                &iced::advanced::renderer::Style {
                    text_color: Color::BLACK,
                },
                iced::mouse::Cursor::Unavailable,
            );
            let pixels = renderer.screenshot(Size::new(WIDTH as u32, 10), 1.0, Color::WHITE);
            cache = ui.into_cache();
            (0..WIDTH)
                .filter(|x| {
                    (0..10).any(|y| {
                        let pixel = &pixels[(y * WIDTH + x) * 4..][..3];
                        pixel[1] > 200 && pixel[0] < 80 && pixel[2] < 80
                    })
                })
                .collect()
        })
        .collect()
}

#[test]
fn a_busy_bar_without_a_value_moves() {
    for sample in [Sampled::Unsampled, Sampled::Sampled(0.0)] {
        let frames = filled(sample, true);
        let starts = frames[1..]
            .iter()
            .map(|columns| *columns.first().expect("a segment in every frame"))
            .collect::<Vec<_>>();
        assert!(starts.last() > starts.first(), "{starts:?}");
        assert!(frames.iter().all(|columns| columns.len() < WIDTH / 2));
        assert!(filled(sample, false).iter().all(Vec::is_empty));
    }
}
