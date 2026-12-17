//! Headless frame collection and optional widget-tree census helpers.
//!
//! The `test-frame` feature supplies a concrete renderer and runtime UI so callers can measure real layout at an explicit size.

use crate::collect::{AppSubtreeCensus, SemanticsCollector, app_subtree_census};
use iced_core::layout::Measure as _;
use iced_core::{Element, Size};

/// Measurements from one laid-out frame.
///
/// `widget_nodes` counts realized widget-tree nodes, including the root, independently of accessibility-node count.
#[derive(Debug)]
pub struct FrameTreeCensus {
    /// Accessibility observations collected from the measured frame.
    pub collector: SemanticsCollector,
    /// Total realised widget-tree nodes, including the root.
    pub widget_nodes: usize,
}

fn tree_node_count(tree: &iced_core::widget::Tree) -> usize {
    1 + tree.children.iter().map(tree_node_count).sum::<usize>()
}

/// Builds and operates a headless frame at `size`, returning its semantic collector.
///
/// The renderer honors `ICED_TEST_BACKEND`; callers should pass the real top-level view so responsive shell behavior is included.
///
/// # Panics
///
/// Panics if the selected headless renderer cannot be initialized.
pub fn collect_frame<'a, Message, Theme>(
    view: Element<'a, Message, Theme, iced_test::renderer::Renderer>,
    size: Size,
) -> SemanticsCollector
where
    Message: 'a,
    Theme: 'a,
{
    use iced_core::renderer::Headless;
    use iced_core::widget::Operation;

    // Each fixture owns out-of-tree widget hand-offs so state from a dropped UI cannot leak into this frame.
    let _runtime_scope = crate::widget_runtime::WidgetRuntimeScope::new();

    // Keep the renderer binding even when its selected fallback is zero-sized because `UserInterface::build` borrows it mutably.
    let mut renderer = iced_test::futures::futures::executor::block_on(
        <iced_test::renderer::Renderer as Headless>::new(
            iced_core::renderer::Settings::default(),
            std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
        ),
    )
    .expect("headless renderer");
    let mut ui = iced_test::runtime::user_interface::UserInterface::build(
        view,
        size,
        iced_test::runtime::user_interface::Cache::default(),
        &mut renderer,
    );
    let mut collector = SemanticsCollector::new();
    ui.operate(&renderer, {
        let op: &mut dyn Operation = &mut collector;
        op
    });
    collector
}

/// Builds, lays out, and operates one frame while counting the realized widget tree.
///
/// The count follows the runtime’s first-cache diff and layout order. It is a widget-node count, not an erased-element or model-inventory count.
///
/// # Panics
///
/// Panics if the selected headless renderer cannot be initialized.
pub fn collect_frame_with_tree_census<'a, Message, Theme>(
    mut view: Element<'a, Message, Theme, iced_test::renderer::Renderer>,
    size: Size,
) -> FrameTreeCensus
where
    Message: 'a,
    Theme: 'a,
{
    use iced_core::layout::{self, Layout};
    use iced_core::renderer::Headless;
    use iced_core::widget::{Operation, Tree};

    // Clear retained focus so the census depends only on this view and size.
    let _runtime_scope = crate::widget_runtime::WidgetRuntimeScope::new();

    let renderer = iced_test::futures::futures::executor::block_on(
        <iced_test::renderer::Renderer as Headless>::new(
            iced_core::renderer::Settings::default(),
            std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
        ),
    )
    .expect("headless renderer");

    // Follow `UserInterface::build`’s first-cache ordering.
    let mut tree = Tree::empty();
    tree.diff(view.as_widget_mut());
    let base =
        view.as_widget_mut()
            .measure(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, size));
    let widget_nodes = tree_node_count(&tree);

    let mut collector = SemanticsCollector::new();
    view.as_widget_mut().operate(
        &mut tree,
        Layout::of(&base),
        &iced_core::Rectangle::with_size(size),
        &renderer,
        {
            let operation: &mut dyn Operation = &mut collector;
            operation
        },
    );

    FrameTreeCensus {
        collector,
        widget_nodes,
    }
}

/// Measurements for the whole realized tree and marked app-owned subtrees.
#[derive(Debug)]
pub struct FrameAppSubtreeCensus {
    /// Accessibility observations collected from the measured frame.
    pub collector: SemanticsCollector,
    /// Total realized widget-tree nodes, including the supplied root.
    pub widget_nodes: usize,
    /// The app-owned subtree total and boundary count.
    pub app: AppSubtreeCensus,
}

/// Builds one frame and counts the complete realized tree plus nodes in outermost marked app-owned subtrees.
///
/// Measurement follows first-cache diff, layout, and operation before a pure tree pass. Nested markers increase the boundary count without double-counting their nodes.
///
/// # Panics
///
/// Panics if the selected headless renderer cannot be initialized.
pub fn collect_frame_with_app_subtree_census<'a, Message, Theme>(
    mut view: Element<'a, Message, Theme, iced_test::renderer::Renderer>,
    size: Size,
) -> FrameAppSubtreeCensus
where
    Message: 'a,
    Theme: 'a,
{
    use iced_core::layout::{self, Layout};
    use iced_core::renderer::Headless;
    use iced_core::widget::{Operation, Tree};

    // Clear retained focus so this measurement is independent of prior fixtures.
    let _runtime_scope = crate::widget_runtime::WidgetRuntimeScope::new();

    let renderer = iced_test::futures::futures::executor::block_on(
        <iced_test::renderer::Renderer as Headless>::new(
            iced_core::renderer::Settings::default(),
            std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
        ),
    )
    .expect("headless renderer");

    // Follow `UserInterface::build`’s first-cache ordering.
    let mut tree = Tree::empty();
    tree.diff(view.as_widget_mut());
    let base =
        view.as_widget_mut()
            .measure(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, size));
    let widget_nodes = tree_node_count(&tree);
    let app = app_subtree_census(&tree);

    let mut collector = SemanticsCollector::new();
    view.as_widget_mut().operate(
        &mut tree,
        Layout::of(&base),
        &iced_core::Rectangle::with_size(size),
        &renderer,
        {
            let operation: &mut dyn Operation = &mut collector;
            operation
        },
    );

    FrameAppSubtreeCensus {
        collector,
        widget_nodes,
        app,
    }
}
