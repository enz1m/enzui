//! An application starts with the user's theme instead of the compiled default.

#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::missing_assert_message,
    reason = "a test crate reports by panicking"
)]
use enzui_core::file_watch::FsBackend;
use enzui_core::theme_file::integration::{ThemeIntegration, ThemeIntegrationConfig};
use enzui_core::theme_file::{ProbeOverride, ThemePaths};
use enzui_theme::EnzThemeMode;
use std::path::Path;
use std::sync::Arc;

#[test]
fn the_theme_file_is_in_place_before_the_first_frame() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("enzui");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("theme.toml"), "version = 1\nmode = \"light\"\n").unwrap();
    let paths = ThemePaths::new(Some(root.path()), None::<&Path>, None::<&Path>);
    let config = ThemeIntegrationConfig::injected(
        paths,
        Arc::new(FsBackend),
        ProbeOverride::None,
        EnzThemeMode::Dark,
    )
    .follow_system_theme(true);

    let (integration, _) = ThemeIntegration::boot_with(config);

    assert_eq!(integration.theme().mode(), EnzThemeMode::Light);
}
