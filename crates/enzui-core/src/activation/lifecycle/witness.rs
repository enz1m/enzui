//! The OS's observation of its background broker, for a caller check made
//! from inside a user namespace.
//!
//! There, a root-owned file shows as owned by the overflow uid, which only
//! proves it belongs to some account outside this user. The OS policy needs
//! the stronger fact, root ownership in the initial namespace, so admission
//! calls the caller descriptor's [`WitnessCall`] on the real system bus and
//! accepts its answer only when:
//!
//! - the answer came from the current owner of the witness's bus name, and
//!   the bus daemon reports that connection as uid 0;
//! - it observes this caller: the same uid, unique bus name, PID, process
//!   start time and boot, in the policy's unit;
//! - it reports the unit and executable root-owned in the initial namespace,
//!   and marks itself an observation.
//!
//! The witness is an observation, not a grant: admission asks again on every
//! call, and a missing service, an error or any mismatch refuses.

use super::admission::WitnessCall;
use serde_json::Value;

const REQUEST: &str = r#"{"schema":1}"#;

/// The caller facts admission has already authenticated on the user bus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Observed<'a> {
    pub(crate) uid: u32,
    pub(crate) bus_name: &'a str,
    pub(crate) pid: u32,
    pub(crate) start_ticks: u64,
    pub(crate) boot_id: &'a str,
    pub(crate) unit: &'a str,
}

/// Why a witness was not accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WitnessRefusal {
    /// No system bus, no witness service, or the service refused or failed.
    Unavailable,
    /// The answer did not come from the witness name's root-owned owner.
    NotSystem,
    /// The answer is malformed or describes another process or unit.
    Mismatch,
}

/// Asks the witness service about the caller and checks the answer against
/// `observed`.
pub(crate) async fn verify(
    call: &WitnessCall,
    observed: &Observed<'_>,
) -> Result<(), WitnessRefusal> {
    let system = zbus::Connection::system()
        .await
        .map_err(|_| WitnessRefusal::Unavailable)?;
    let reply = system
        .call_method(
            Some(call.bus.as_str()),
            call.path.as_str(),
            Some(call.interface.as_str()),
            call.method.as_str(),
            &(REQUEST,),
        )
        .await
        .map_err(|_| WitnessRefusal::Unavailable)?;
    let header = reply.header();
    let sender = header.sender().ok_or(WitnessRefusal::NotSystem)?;
    let bus = zbus::fdo::DBusProxy::new(&system)
        .await
        .map_err(|_| WitnessRefusal::Unavailable)?;
    let owner = bus
        .get_name_owner(
            zbus::names::BusName::try_from(call.bus.as_str())
                .map_err(|_| WitnessRefusal::NotSystem)?,
        )
        .await
        .map_err(|_| WitnessRefusal::NotSystem)?;
    if owner.as_str() != sender.as_str() {
        return Err(WitnessRefusal::NotSystem);
    }
    let uid = bus
        .get_connection_unix_user(zbus::names::BusName::from(sender.clone()))
        .await
        .map_err(|_| WitnessRefusal::NotSystem)?;
    if uid != 0 {
        return Err(WitnessRefusal::NotSystem);
    }
    let response: String = reply
        .body()
        .deserialize()
        .map_err(|_| WitnessRefusal::Mismatch)?;
    matches(&response, observed)
}

/// Whether `response` is a schema-1 witness of exactly `observed`.
pub(crate) fn matches(response: &str, observed: &Observed<'_>) -> Result<(), WitnessRefusal> {
    let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(response) else {
        return Err(WitnessRefusal::Mismatch);
    };
    let number = |key: &str| fields.get(key).and_then(Value::as_u64);
    let text = |key: &str| fields.get(key).and_then(Value::as_str);
    let flag = |key: &str| fields.get(key).and_then(Value::as_bool);
    let agrees = number("schema") == Some(1)
        && number("uid") == Some(u64::from(observed.uid))
        && text("user_bus_name") == Some(observed.bus_name)
        && number("pid") == Some(u64::from(observed.pid))
        && number("start_ticks") == Some(observed.start_ticks)
        && text("boot_id") == Some(observed.boot_id)
        && text("unit") == Some(observed.unit)
        && flag("initial_namespace_root_owned") == Some(true)
        && flag("observation_only") == Some(true)
        && ["control_group", "unit_sha256", "executable_sha256"]
            .iter()
            .all(|key| text(key).is_some_and(|value| !value.is_empty()));
    if agrees {
        Ok(())
    } else {
        Err(WitnessRefusal::Mismatch)
    }
}

/// This boot's id, as `/proc` reports it.
pub(crate) fn boot_id() -> Option<String> {
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .ok()
        .map(|id| id.trim().to_owned())
        .filter(|id| !id.is_empty())
}
