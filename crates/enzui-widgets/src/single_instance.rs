//! One instance per user: a second launch hands its files to the window
//! already running instead of starting a second copy.
//!
//! [`SingleInstance::start`] is the first thing `main` does. The first
//! process owns the application and gets what it was launched with; a later
//! launch forwards its files and exits. The owner returns
//! [`SingleInstance::subscription`] from its subscription and calls
//! [`SingleInstance::drain`] when it wakes: that yields what to open and the
//! task that raises its window.
//!
//! ```ignore
//! fn main() -> iced::Result {
//!     let (instance, launch) = match SingleInstance::start("org.example.Notes") {
//!         InstanceStart::Owner(instance, launch) => (instance, launch),
//!         InstanceStart::Forwarded => return Ok(()),
//!     };
//!     // Move both into the application state; open `launch` first.
//! }
//! // subscription: self.instance.subscription(|_| Message::Launched)
//! // update, on Message::Launched:
//! //     let (opened, raise) = self.instance.drain(self.window);
//! //     for intent in opened { self.open(intent) }
//! //     return raise;
//! ```
//!
//! Without a session bus the application runs on its own: it owns itself and
//! no later launch reaches it. Behind the `application-dbus` feature.

use std::time::Instant;

use enzui_core::activation::dbus::search::{SearchActivation, SearchInbox, SearchProvider};
use enzui_core::activation::dbus::{
    ApplicationService, ApplicationServiceError, ApplicationStart, ApplicationWake,
};
use enzui_core::activation::lifecycle::{LifecycleCallers, StopControl};
use enzui_core::activation::{
    ActivationBroker, ActivationContext, ApplicationIntent, InboundActivationToken,
    launch_request_from_env,
};
use iced::{Subscription, Task, window};

/// How many forwarded launches one [`SingleInstance::drain`] takes.
const DRAIN_LIMIT: usize = 16;

/// What [`SingleInstance::start`] found.
#[expect(
    clippy::large_enum_variant,
    reason = "built once in `main` and moved into the application; boxing would only add a deref for every caller"
)]
pub enum InstanceStart {
    /// This process owns the application, launched with this intent:
    /// [`ApplicationIntent::Open`] with the files named on the command line,
    /// or [`ApplicationIntent::Activate`].
    Owner(SingleInstance, ApplicationIntent),
    /// Another process owns it and has the launch; exit.
    Forwarded,
}

impl std::fmt::Debug for InstanceStart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Owner(instance, intent) => f
                .debug_tuple("Owner")
                .field(instance)
                .field(intent)
                .finish(),
            Self::Forwarded => f.write_str("Forwarded"),
        }
    }
}

/// The owning process's end of single-instance launching.
pub struct SingleInstance {
    service: Option<ApplicationService>,
    broker: ActivationBroker,
    searches: Option<SearchInbox>,
}

impl std::fmt::Debug for SingleInstance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SingleInstance")
            .field("shared", &self.service.is_some())
            .finish_non_exhaustive()
    }
}

impl SingleInstance {
    /// Claims `application_id` on the session bus, or forwards this launch
    /// to the process that holds it. Uses the same id as the desktop entry
    /// and the window.
    #[must_use]
    pub fn start(application_id: &str) -> InstanceStart {
        let launch = launch_request_from_env();
        Self::start_with_intent(application_id, &launch.intent)
    }

    /// Claims the session-bus identity or forwards an explicit intent, retaining
    /// startup activation context from the environment before the GUI consumes it.
    #[must_use]
    pub fn start_with_intent(application_id: &str, intent: &ApplicationIntent) -> InstanceStart {
        let mut token = InboundActivationToken::from_env().ok().flatten();
        let started = ApplicationService::connect_or_forward_with_token(
            application_id,
            Some(intent),
            &mut token,
        );
        Self::from_start(started, intent.clone())
    }

    // A refused forward must never start a second owner of the same identity.
    fn from_start(
        started: Result<ApplicationStart, enzui_core::activation::dbus::ApplicationServiceError>,
        intent: ApplicationIntent,
    ) -> InstanceStart {
        use enzui_core::activation::dbus::ApplicationServiceError as Error;
        match started {
            Ok(ApplicationStart::Reused) => InstanceStart::Forwarded,
            Ok(ApplicationStart::Owner(service)) => {
                InstanceStart::Owner(Self::with_service(Some(service)), intent)
            }
            Err(error @ (Error::Forward(_) | Error::NameNotAcquired(_))) => {
                log::warn!(
                    target: "enzui::single_instance",
                    "the running instance did not take this launch: {error}"
                );
                InstanceStart::Forwarded
            }
            Err(error) => {
                log::warn!(target: "enzui::single_instance", "running on its own: {error}");
                InstanceStart::Owner(Self::with_service(None), intent)
            }
        }
    }

    /// [`Self::start`] on the bus at `address` with an explicit launch
    /// `intent`, for a sandbox or a test bus.
    #[must_use]
    pub fn start_on(
        application_id: &str,
        address: &str,
        intent: &ApplicationIntent,
    ) -> InstanceStart {
        let mut token = None;
        let started = ApplicationService::connect_or_forward_with_token_to_address(
            application_id,
            address,
            Some(intent),
            &mut token,
        );
        Self::from_start(started, intent.clone())
    }

    /// Claims `application_id` on the session bus or forwards this launch to
    /// the running owner, failing instead of falling back to an unshared
    /// standalone instance.
    ///
    /// Use this in apps that persist state so a transient D-Bus failure or
    /// refused handoff never creates a second writer.
    ///
    /// # Errors
    /// The startup activation token is invalid, the session bus is
    /// unreachable, or the running owner refused the launch.
    pub fn try_start(application_id: &str) -> Result<InstanceStart, ApplicationServiceError> {
        let launch = launch_request_from_env();
        Self::try_start_with_intent(application_id, &launch.intent)
    }

    /// [`Self::try_start`] with an explicit launch `intent`.
    ///
    /// # Errors
    /// The startup activation token is invalid, the session bus is
    /// unreachable, or the running owner refused the launch.
    pub fn try_start_with_intent(
        application_id: &str,
        intent: &ApplicationIntent,
    ) -> Result<InstanceStart, ApplicationServiceError> {
        let mut token = InboundActivationToken::from_env()
            .map_err(|_| ApplicationServiceError::InvalidRequest)?;
        let started = ApplicationService::connect_or_forward_with_token(
            application_id,
            Some(intent),
            &mut token,
        );
        Self::from_try_start(started, intent.clone())
    }

    /// [`Self::try_start`] on the bus at `address` with an explicit launch
    /// `intent`, for a sandbox or a test bus.
    ///
    /// # Errors
    /// The bus at `address` is unreachable or the running owner refused the
    /// launch.
    pub fn try_start_on(
        application_id: &str,
        address: &str,
        intent: &ApplicationIntent,
    ) -> Result<InstanceStart, ApplicationServiceError> {
        let mut token = None;
        let started = ApplicationService::connect_or_forward_with_token_to_address(
            application_id,
            address,
            Some(intent),
            &mut token,
        );
        Self::from_try_start(started, intent.clone())
    }

    fn from_try_start(
        started: Result<ApplicationStart, ApplicationServiceError>,
        intent: ApplicationIntent,
    ) -> Result<InstanceStart, ApplicationServiceError> {
        match started? {
            ApplicationStart::Reused => Ok(InstanceStart::Forwarded),
            ApplicationStart::Owner(service) => {
                Ok(InstanceStart::Owner(Self::from_service(service), intent))
            }
        }
    }

    /// Wraps an already-claimed [`ApplicationService`] (for example from
    /// `enzui_agent_app::claim_background`) as a shared [`SingleInstance`].
    #[must_use]
    pub fn from_service(service: ApplicationService) -> Self {
        Self::with_service(Some(service))
    }

    /// An instance no later launch reaches, as when there is no session bus.
    #[must_use]
    pub fn standalone() -> Self {
        Self::with_service(None)
    }

    fn with_service(service: Option<ApplicationService>) -> Self {
        Self {
            service,
            broker: ActivationBroker::default(),
            searches: None,
        }
    }

    /// Whether later launches reach this process.
    #[must_use]
    pub fn is_shared(&self) -> bool {
        self.service.is_some()
    }

    /// Serves the OS lifecycle interface (`application-lifecycle-v1`) on this
    /// instance's own application connection, answering only `callers`
    /// (normally [`LifecycleCallers::installed`]) with the caller
    /// authentication [`ApplicationService::serve_lifecycle`] describes.
    /// Publish pending work and stop consequences through the returned
    /// control; an accepted stop wakes [`Self::subscription`] like a forwarded
    /// launch, so check [`StopControl::take_stop`] when it fires.
    ///
    /// `Ok(None)` when the instance runs on its own: without a session bus
    /// there is no OS to report to.
    ///
    /// # Errors
    /// The interface could not be served, or is already served.
    pub fn serve_lifecycle(
        &self,
        callers: impl Into<LifecycleCallers>,
    ) -> Result<Option<StopControl>, ApplicationServiceError> {
        self.service
            .as_ref()
            .map(|service| service.serve_lifecycle(callers))
            .transpose()
    }

    /// [`Self::serve_lifecycle`] answering only processes running this same
    /// executable: tests and harnesses that play the OS from the app's own
    /// binary.
    ///
    /// # Errors
    /// The interface could not be served, or is already served.
    pub fn serve_lifecycle_admitting_own_executable(
        &self,
    ) -> Result<Option<StopControl>, ApplicationServiceError> {
        self.service
            .as_ref()
            .map(ApplicationService::serve_lifecycle_admitting_own_executable)
            .transpose()
    }

    /// A message whenever a later launch has been forwarded here
    /// (`|_| Message::Launched`); answer it with [`Self::drain`].
    pub fn subscription<Message>(
        &self,
        on_launch: fn(ApplicationWake) -> Message,
    ) -> Subscription<Message>
    where
        Message: Send + 'static,
    {
        match &self.service {
            // `map` takes only zero-sized closures; the constructor rides
            // along as subscription data instead.
            Some(service) => service
                .wake_subscription(1)
                .with(on_launch)
                .map(|(on_launch, wake)| on_launch(wake)),
            None => Subscription::none(),
        }
    }

    /// Answers the desktop's Search with `provider`, on this instance's own
    /// bus name. A choice wakes [`Self::subscription`] like a forwarded
    /// launch; take it with [`Self::drain_searches`]. The provider must never
    /// bring up UI. Without a session bus nothing asks it.
    ///
    /// # Errors
    /// The interface could not be served, or is already served.
    pub fn serve_search(
        &mut self,
        provider: SearchProvider,
    ) -> Result<(), ApplicationServiceError> {
        if let Some(service) = &self.service {
            self.searches = Some(service.serve_search(provider)?);
        }
        Ok(())
    }

    /// What the user chose in the desktop's Search, and the task that raises
    /// `window` (the most recently opened one when `None`) for it.
    pub fn drain_searches<Message>(
        &mut self,
        window: Option<window::Id>,
    ) -> (Vec<SearchActivation>, Task<Message>)
    where
        Message: Send + 'static,
    {
        let Some(searches) = &self.searches else {
            return (Vec::new(), Task::none());
        };
        let mut chosen = searches.drain(&mut self.broker, Instant::now(), DRAIN_LIMIT);
        let raises: Vec<_> = chosen
            .iter_mut()
            .map(|activation| raise(window, activation.context.take()))
            .collect();
        (chosen, Task::batch(raises))
    }

    /// The forwarded launches: what each asked to open, and the task that
    /// raises `window` (the most recently opened one when `None`) with the
    /// launcher's activation token, so the compositor brings it forward.
    pub fn drain<Message>(
        &mut self,
        window: Option<window::Id>,
    ) -> (Vec<ApplicationIntent>, Task<Message>)
    where
        Message: Send + 'static,
    {
        let Some(service) = self.service.as_mut() else {
            return (Vec::new(), Task::none());
        };
        let calls = service.drain(&mut self.broker, Instant::now(), DRAIN_LIMIT);
        let mut intents = Vec::with_capacity(calls.len());
        let mut raises = Vec::new();
        for call in calls {
            intents.push(call.intent);
            raises.push(raise(window, call.context));
        }
        (intents, Task::batch(raises))
    }
}

fn raise<Message: Send + 'static>(
    window: Option<window::Id>,
    mut context: Option<ActivationContext>,
) -> Task<Message> {
    let target = match window {
        Some(window) => Task::done(Some(window)),
        None => window::latest(),
    };
    target.then(move |window| match (window, context.take()) {
        (Some(window), Some(context)) => context.activate(window, Instant::now()).discard(),
        (Some(window), None) => window::gain_focus(window),
        (None, _) => Task::none(),
    })
}

#[cfg(test)]
mod fallback_tests {
    use super::*;
    use enzui_core::activation::dbus::ApplicationServiceError as Error;

    /// Only an unreachable bus runs the app on its own; a running instance
    /// that refused this launch is never joined by a second one.
    #[test]
    fn a_refusing_owner_is_not_joined_by_a_second_instance() {
        for refused in [
            Error::Forward("busy".into()),
            Error::NameNotAcquired("taken".into()),
        ] {
            assert!(matches!(
                SingleInstance::from_start(Err(refused), ApplicationIntent::Activate),
                InstanceStart::Forwarded
            ));
        }
        for unreachable in [Error::Connect("no bus".into()), Error::Timeout] {
            assert!(matches!(
                SingleInstance::from_start(Err(unreachable), ApplicationIntent::Activate),
                InstanceStart::Owner(..)
            ));
        }
    }

    #[test]
    fn try_start_never_falls_back_to_standalone_on_bus_or_forward_errors() {
        for error in [
            Error::Connect("no bus".into()),
            Error::Timeout,
            Error::Runtime("no runtime".into()),
            Error::Forward("busy".into()),
            Error::NameNotAcquired("taken".into()),
            Error::InvalidRequest,
        ] {
            assert!(
                SingleInstance::from_try_start(Err(error), ApplicationIntent::Activate).is_err()
            );
        }
        assert!(matches!(
            SingleInstance::from_try_start(
                Ok(ApplicationStart::Reused),
                ApplicationIntent::Activate
            ),
            Ok(InstanceStart::Forwarded)
        ));
    }

    #[test]
    fn try_start_on_unreachable_bus_returns_error() {
        let result = SingleInstance::try_start_on(
            "dev.enzim.TestSingleWriter",
            "unix:path=/nonexistent/enzui-single-writer-test.sock",
            &ApplicationIntent::Activate,
        );
        assert!(result.is_err());
    }
}
