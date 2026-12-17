//! Button primitive with pointer, touch, keyboard and routed activation.
//!
//! Standalone enabled buttons join the focus ring. Enter activates on press;
//! Space activates on release. A pointer or touch press clears an activatable
//! button's focus, leaving Space and Enter available to window shortcuts.
//! Tab traversal and programmatic focus can focus the button, and keyboard
//! activation preserves focus. Embedded buttons delegate keyboard and focus
//! registration to their owner while retaining pointer and routed activation.
//!
//! Named standalone buttons retain an accessibility target while mounted.
//! Supply an explicit ID for changing labels, reordered lists and embedded buttons. Styles
//! receive [`FocusStatus`]; hover fill and a focus-visible ring can coexist.
//! The neutral default uses live-theme ink and hover/press washes.
//!
//! Transparent controls cannot inspect ancestor paint. Supply
//! [`FocusButton::disabled_on`] when the composing caller owns an opaque
//! backdrop; default-ring colour assumes the palette page background.

use enzui_core::collect::SemanticsNode;
use enzui_core::focus::{FocusState, PressFocus, activation_from_key, press_focus_from_cursor};
use enzui_core::semantics::Semantics;
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Shell, Widget, renderer};
use iced::widget::button::{Catalog, Style, StyleFn};
use iced::{
    Background, Border, Color, Element, Event, Length, Padding, Rectangle, Size, keyboard, mouse,
    touch, window,
};
mod builder;
mod ring;
mod status;
mod widget;
pub(crate) use widget::inset_background_bounds;

pub use builder::*;
pub use ring::*;
pub use status::*;
