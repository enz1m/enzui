//! Window wake registrations across source changes and widget teardown.

use enzui_external_image::{
    DmaBuf, ExternalFrame, ExternalFrameSource, Lease, enz_external_image,
    enz_external_image_source, fourcc,
};
use iced::advanced::renderer::Headless;
use iced::advanced::shell::{Bus, Waker};
use iced::{Element, Event, Size, mouse, window};
use iced_test::runtime::user_interface::{Cache, UserInterface};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

type Ui = UserInterface<'static, (), iced::Theme, iced::Renderer>;

fn renderer() -> iced::Renderer {
    iced_test::futures::futures::executor::block_on(<iced::Renderer as Headless>::new(
        iced::advanced::renderer::Settings::default(),
        Some("tiny-skia"),
    ))
    .expect("software renderer")
}

fn build(renderer: &mut iced::Renderer, cache: Cache, element: Element<'static, ()>) -> Ui {
    UserInterface::build(element, Size::new(32., 32.), cache, renderer)
}

fn update(ui: &mut Ui, renderer: &mut iced::Renderer, waker: &Waker) {
    let _ = ui.update(
        &window::Headless,
        waker,
        &[Event::Window(window::Event::Focused)],
        mouse::Cursor::Unavailable,
        renderer,
        &mut Bus::new(),
    );
}

fn counter() -> (Arc<AtomicUsize>, Waker) {
    let count = Arc::new(AtomicUsize::new(0));
    let observed = Arc::clone(&count);
    (
        count,
        Waker::new(move || {
            observed.fetch_add(1, Ordering::Relaxed);
        }),
    )
}

#[test]
fn each_window_stops_receiving_wakes_when_it_leaves_a_source() {
    let source = ExternalFrameSource::new();
    let other = ExternalFrameSource::new();
    let (a, first) = counter();
    let (b, second) = counter();
    let seen = || (a.load(Ordering::Relaxed), b.load(Ordering::Relaxed));
    let mut r = renderer();
    let mount = |r: &mut _, cache, s: &ExternalFrameSource| {
        build(r, cache, enz_external_image_source(s).into())
    };
    let mut left = mount(&mut r, Cache::default(), &source);
    let mut right = mount(&mut r, Cache::default(), &source);
    update(&mut left, &mut r, &first);
    update(&mut right, &mut r, &second);
    let left = mount(&mut r, left.into_cache(), &source);
    source.clear();
    assert_eq!(seen(), (1, 1));
    let mut left = mount(&mut r, left.into_cache(), &other);
    source.clear();
    assert_eq!(seen(), (1, 2));
    update(&mut left, &mut r, &first);
    other.clear();
    assert_eq!(seen(), (2, 2));
    drop(right);
    source.clear();
    assert_eq!(seen(), (2, 2));
    let frame = ExternalFrame::new(
        DmaBuf {
            width: 1,
            height: 1,
            format: fourcc::ARGB8888,
            modifier: 0,
            allocation: 1,
            planes: vec![],
        },
        Lease::none(),
    );
    let _static_view = build(&mut r, left.into_cache(), enz_external_image(&frame).into());
    other.clear();
    assert_eq!(seen(), (2, 2));
}

#[test]
fn dropping_a_replaced_or_retired_waker_can_publish_to_its_source() {
    struct OnDrop(ExternalFrameSource, Arc<AtomicUsize>);
    impl Drop for OnDrop {
        fn drop(&mut self) {
            self.0.clear();
            self.1.fetch_add(1, Ordering::Relaxed);
        }
    }

    let (done, finished) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let source = ExternalFrameSource::new();
        let dropped = Arc::new(AtomicUsize::new(0));
        let make_waker = || {
            let guard = OnDrop(source.clone(), Arc::clone(&dropped));
            Waker::new(move || {
                let _ = &guard;
            })
        };
        let mut r = renderer();
        let mut ui = build(
            &mut r,
            Cache::default(),
            enz_external_image_source(&source).into(),
        );
        update(&mut ui, &mut r, &make_waker());
        update(&mut ui, &mut r, &make_waker());
        assert_eq!(dropped.load(Ordering::Relaxed), 1);
        drop(ui);
        assert_eq!(dropped.load(Ordering::Relaxed), 2);
        done.send(()).unwrap();
    });
    finished
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("waker destruction must not deadlock");
    worker.join().unwrap();
}
