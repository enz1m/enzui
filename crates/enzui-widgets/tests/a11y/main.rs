//! integration-target consolidation: one binary for the a11y_* integration tests.
//!
//! Each `tests/a11y/<x>.rs` module is declared here.
//! Cargo links this file once instead of linking 15 separate binaries against
//! the whole 254k-line widgets crate. The test sources are unchanged.

#![allow(
    missing_docs,
    unreachable_pub,
    clippy::missing_panics_doc,
    clippy::missing_errors_doc,
    clippy::panic,
    clippy::unwrap_used,
    clippy::unwrap_in_result,
    clippy::print_stdout,
    clippy::string_slice,
    clippy::missing_assert_message,
    reason = "a test crate reports by panicking and printing, and none of it is public API"
)]

mod no_widget_lost_set_value;

mod open_context_menu;

mod text_runs;
