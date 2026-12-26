//! Integration tests for menus, anchored popups, and tooltips.
//!
//! Run a gate with `cargo wt --test menus_popups_tooltips <filter>`.
//! Use the named Cargo target directly.
//! Register test modules below; the workspace source-reachability check catches
//! files that are not compiled by any target.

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

#[path = "../common/corner_probe.rs"]
pub mod corner_probe;

mod menu_width_follows_content;
mod search_results_wait_for_query;
mod settings_row_widths;
mod tab_marks_first_row;
mod text_fields_open_the_edit_menu;
