//! `dev.enzui.SearchProvider1` over a private bus, called as the desktop's
//! Search calls it: bounded answers, one activation per choice with its
//! token, a newer query superseding a running one, and the deadline.

use super::{APP_ID, APP_PATH, PrivateBus, platform_data};
use enzui_core::activation::ActivationBroker;
use enzui_core::activation::dbus::ApplicationService;
use enzui_core::activation::dbus::search::{
    DEFAULT_SEARCH_LIMIT, MAX_SEARCH_RESULTS, SEARCH_INTERFACE, SearchInbox, SearchProvider,
    SearchRequest, SearchResult,
};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use zbus::zvariant::OwnedValue;

/// Thirty results for any query, but none for `slow` or `late` until they
/// have waited.
fn provider() -> SearchProvider {
    SearchProvider::new(|query| async move {
        match query.text.as_str() {
            "slow" => tokio::time::sleep(Duration::from_secs(10)).await,
            "late" => tokio::time::sleep(Duration::from_secs(3)).await,
            _ => {}
        }
        (0..30)
            .map(|i| {
                SearchResult::new(format!("msg-{i}"), format!("{} {i}", query.text))
                    .unwrap()
                    .subtitle("from Ada")
                    .icon("mail-unread")
                    .score(0.5)
            })
            .collect()
    })
}

struct Desktop {
    _bus: PrivateBus,
    service: ApplicationService,
    inbox: SearchInbox,
    runtime: tokio::runtime::Runtime,
    proxy: zbus::Proxy<'static>,
}

fn desktop() -> Desktop {
    let bus = PrivateBus::spawn();
    let service = ApplicationService::connect_to_address(APP_ID, &bus.address).unwrap();
    let inbox = service.serve_search(provider()).unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let proxy = runtime.block_on(async {
        let connection = zbus::connection::Builder::address(bus.address.as_str())
            .unwrap()
            .build()
            .await
            .unwrap();
        zbus::Proxy::new_owned(connection, APP_ID, APP_PATH, SEARCH_INTERFACE)
            .await
            .unwrap()
    });
    Desktop {
        _bus: bus,
        service,
        inbox,
        runtime,
        proxy,
    }
}

fn proxy_for(desktop: &Desktop, interface: &'static str) -> zbus::Proxy<'static> {
    desktop.runtime.block_on(async {
        zbus::Proxy::new_owned(
            desktop.proxy.connection().clone(),
            APP_ID,
            APP_PATH,
            interface,
        )
        .await
        .unwrap()
    })
}

type KRunnerMatch = (
    String,
    String,
    String,
    i32,
    f64,
    HashMap<String, OwnedValue>,
);
