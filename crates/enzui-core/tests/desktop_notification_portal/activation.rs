use super::activation_child::child_activation_environment;
use super::private_bus::PrivateBus;
use enzui_core::activation::ActivationBroker;
use enzui_core::app_data::AppId;
use enzui_core::portal::dbus_backend::DbusBackend;
use enzui_core::portal::notification::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::zvariant::{OwnedValue, Str, Value};

const SERVICE: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const INTERFACE: &str = "org.freedesktop.portal.Notification";
type Client = DesktopNotificationClient<DbusBackend>;
type Posted = Arc<Mutex<Vec<(String, String)>>>;

struct Server {
    posted: Posted,
}

#[zbus::interface(name = "org.freedesktop.portal.Notification")]
impl Server {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        2
    }

    #[zbus(property, name = "SupportedOptions")]
    fn supported_options(&self) -> HashMap<String, OwnedValue> {
        HashMap::new()
    }

    fn add_notification(
        &self,
        id: &str,
        _notification: HashMap<String, OwnedValue>,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) {
        self.posted
            .lock()
            .unwrap()
            .push((id.to_owned(), header.sender().unwrap().to_string()));
    }

    fn remove_notification(&self, _id: &str) {}
}

async fn event(client: &mut Client) -> NotificationEvent {
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            if let Some(event) = client.poll_event() {
                return event;
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    })
    .await
    .expect("portal notification deadline")
}

async fn emit(
    connection: &zbus::Connection,
    destination: &str,
    id: &str,
    data: HashMap<String, OwnedValue>,
) {
    let platform = OwnedValue::try_from(Value::from(data)).unwrap();
    tokio::time::timeout(
        Duration::from_secs(3),
        connection.emit_signal(
            Some(destination),
            PATH,
            INTERFACE,
            "ActionInvoked",
            &(id, "open", vec![platform]),
        ),
    )
    .await
    .unwrap()
    .unwrap();
}

fn field(value: &str) -> OwnedValue {
    OwnedValue::from(Str::from(value))
}
