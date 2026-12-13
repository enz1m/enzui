//! One asynchronous binding for desktop, font and accessibility preferences.
//! Each reader owns its connection, timeouts and signal subscription.
#[cfg(feature = "desktop-settings-portal")]
use std::collections::HashMap;
use zbus::zvariant::{OwnedValue, Value};

#[cfg(feature = "desktop-settings-portal")]
pub(crate) type Namespaces = HashMap<String, HashMap<String, OwnedValue>>;

#[zbus::proxy(
    gen_blocking = false,
    interface = "org.freedesktop.portal.Settings",
    default_service = "org.freedesktop.portal.Desktop",
    default_path = "/org/freedesktop/portal/desktop"
)]
pub(crate) trait Settings {
    #[cfg(feature = "desktop-settings-portal")]
    fn read_all(&self, namespaces: &[&str]) -> zbus::Result<Namespaces>;

    fn read_one(&self, namespace: &str, key: &str) -> zbus::Result<OwnedValue>;

    #[cfg(any(feature = "desktop-font-portal", feature = "a11y-preferences-portal"))]
    fn read(&self, namespace: &str, key: &str) -> zbus::Result<OwnedValue>;

    #[zbus(signal)]
    fn setting_changed(&self, namespace: &str, key: &str, value: Value<'_>) -> zbus::Result<()>;
}
