//! The Settings control interface, `org.enzimos.AI1.Control`.
//!
//! Only available on a trusted channel ([`Client::trusted`]) whose role is
//! `settings` (all methods) or `shell` (read-only methods).
use crate::client::{Client, OBJECT_PATH};
use crate::error::{Error, Result};
use crate::values::Results;
use futures_util::StreamExt;
use std::collections::HashMap;
use std::os::fd::{AsFd, BorrowedFd};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{MatchRule, MessageStream, message::Type as MessageType};

/// Interface name.
pub const INTERFACE: &str = "org.enzimos.AI1.Control";
/// Job interface name.
pub const JOB_INTERFACE: &str = "org.enzimos.AI1.Control.Job";

/// Service ids, including the Assistant (`chat`) and Voice Typing
/// (`dictation`) routes.
pub mod service {
    pub use crate::types::capability::*;
    /// The Assistant's local chat model.
    pub const CHAT: &str = "chat";
    /// Voice Typing (streaming speech).
    pub const DICTATION: &str = "dictation";
}

/// A runtime choice for a service.
#[derive(Debug, Clone)]
pub struct Runtime {
    /// `cpu`, `vulkan`, `cuda`, `sycl`, `openvino`, …
    pub id: String,
    /// Installed and usable.
    pub available: bool,
    /// A local benchmark validated this runtime.
    pub qualified: bool,
    /// Selected for the service.
    pub selected: bool,
}

/// An entry of the "AI services" list.
#[derive(Debug, Clone)]
pub struct Service {
    /// Service id.
    pub id: String,
    /// English title.
    pub title: String,
    /// `ready`, `installable`, `unavailable` or `disabled`.
    pub state: String,
    /// Not turned off by the user.
    pub enabled: bool,
    /// Selected model id, empty when none is installed.
    pub model: String,
    /// Selected runtime id.
    pub runtime: String,
    /// Runtimes installed for this service.
    pub runtimes: Vec<Runtime>,
    /// Whether the selected model is loaded.
    pub resident: bool,
    /// Expected peak memory of the selected model.
    pub memory_mib: u32,
    /// Languages.
    pub languages: Vec<String>,
}

/// An installed or downloadable model.
#[derive(Debug, Clone)]
pub struct Model {
    /// Model id.
    pub id: String,
    /// Display title.
    pub title: String,
    /// Services it can serve.
    pub services: Vec<String>,
    /// Installed.
    pub installed: bool,
    /// A signed catalog offer exists and it is not installed.
    pub downloadable: bool,
    /// `system`, `catalog` or `user`.
    pub source: String,
    /// Services configured to use this model.
    pub selected_for: Vec<String>,
    /// Download or installed size.
    pub bytes: u64,
    /// Expected peak memory.
    pub memory_mib: u32,
    /// SPDX id or `user-provided`.
    pub license: String,
    /// License text URL.
    pub license_url: String,
    /// Required attribution.
    pub attribution: String,
    /// Runtime ids.
    pub runtimes: Vec<String>,
    /// Languages.
    pub languages: Vec<String>,
    /// `basic`, `standard` or `high`.
    pub quality: String,
    /// Can be removed (not a system model).
    pub removable: bool,
}

/// A GPU seen by the memory policy.
#[derive(Debug, Clone)]
pub struct Gpu {
    /// Device name.
    pub name: String,
    /// Total VRAM.
    pub vram_total_mib: u32,
    /// Free VRAM at the time of the query.
    pub vram_free_mib: u32,
    /// Shares system RAM (integrated GPU).
    pub unified: bool,
}

/// The AI memory cap and model lifetime settings.
#[derive(Debug, Clone)]
pub struct MemoryPolicy {
    /// Pass back to [`Control::set_memory_policy`].
    pub revision: String,
    /// Current cap for all local AI.
    pub cap_mib: u32,
    /// Default cap for the detected RAM.
    pub default_cap_mib: u32,
    /// Smallest allowed cap.
    pub min_cap_mib: u32,
    /// Largest cap Settings may offer.
    pub safe_max_cap_mib: u32,
    /// Installed RAM.
    pub ram_total_mib: u32,
    /// Available RAM now.
    pub ram_available_mib: u32,
    /// GPUs.
    pub gpus: Vec<Gpu>,
    /// VRAM budget for GPU runtimes.
    pub gpu_cap_mib: u32,
    /// Largest VRAM budget Settings may offer.
    pub gpu_safe_max_mib: u32,
    /// AI memory usage at the time of the query.
    pub used_mib: u32,
    /// Idle grace period before a model unloads.
    pub idle_unload_seconds: u32,
    /// Smallest grace period.
    pub idle_unload_min: u32,
    /// Largest grace period.
    pub idle_unload_max: u32,
}

/// Changes for [`Control::set_memory_policy`]; `None` keeps the value.
#[derive(Debug, Clone, Default)]
pub struct MemoryChanges {
    /// New cap.
    pub cap_mib: Option<u32>,
    /// New VRAM budget.
    pub gpu_cap_mib: Option<u32>,
    /// New idle grace period.
    pub idle_unload_seconds: Option<u32>,
}

/// A remembered Flatpak consent grant.
#[derive(Debug, Clone)]
pub struct Grant {
    /// Flatpak app id.
    pub app_id: String,
    /// Capability id.
    pub capability: String,
    /// Allowed (false: remembered denial).
    pub granted: bool,
    /// Last use, Unix seconds.
    pub last_used_unix: u64,
}

/// Session activity for one app and capability.
#[derive(Debug, Clone)]
pub struct Activity {
    /// Flatpak app id, or empty for a native app.
    pub app_id: String,
    /// Display title.
    pub title: String,
    /// Capability id.
    pub capability: String,
    /// Requests this session.
    pub requests: u32,
    /// Failed requests.
    pub failures: u32,
    /// Last request, Unix seconds.
    pub last_unix: u64,
}

/// A benchmark result.
#[derive(Debug, Clone)]
pub struct BenchmarkResult {
    /// Runtime id.
    pub runtime: String,
    /// Model id.
    pub model: String,
    /// The runtime worked and produced a valid result.
    pub ok: bool,
    /// Model load time.
    pub load_ms: u32,
    /// Time to the first result.
    pub first_result_ms: u32,
    /// Whole benchmark.
    pub total_ms: u32,
    /// Peak memory.
    pub peak_memory_mib: u32,
    /// Throughput in `unit`.
    pub throughput: f64,
    /// `lines/s`, `texts/s`, `x realtime` or `images/s`.
    pub unit: String,
}

/// An install or benchmark job.
pub struct Job {
    client: Client,
    path: OwnedObjectPath,
    stream: MessageStream,
    finished: bool,
}

impl std::fmt::Debug for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Job")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

/// What a job reported.
#[derive(Debug)]
pub enum JobEvent {
    /// Bytes (installs) or steps (benchmarks) done of total.
    Progress {
        /// Done.
        done: u64,
        /// Total.
        total: u64,
    },
    /// The job ended.
    Finished(Result<Results>),
}

impl Job {
    /// Job object path.
    pub fn path(&self) -> &str {
        self.path.as_str()
    }

    /// Waits for the next progress update or the end.
    pub async fn next_event(&mut self) -> JobEvent {
        while !self.finished {
            let Some(Ok(message)) = self.stream.next().await else {
                break;
            };
            let header = message.header();
            if header.path().map(zbus::zvariant::ObjectPath::as_str) != Some(self.path.as_str()) {
                continue;
            }
            match header.member().map(zbus::names::MemberName::as_str) {
                Some("Progress") => {
                    if let Ok((done, total)) = message.body().deserialize::<(u64, u64)>() {
                        return JobEvent::Progress { done, total };
                    }
                }
                Some("Finished") => {
                    self.finished = true;
                    let result = message
                        .body()
                        .deserialize::<(u32, HashMap<String, OwnedValue>)>()
                        .map_err(|e| Error::Protocol(e.to_string()));
                    return JobEvent::Finished(
                        result.and_then(|(code, r)| job_result(code, Results(r))),
                    );
                }
                _ => {}
            }
        }
        self.finished = true;
        JobEvent::Finished(self.fetch().await)
    }

    /// Waits for the end.
    ///
    /// # Errors
    /// The job's error.
    pub async fn result(mut self) -> Result<Results> {
        loop {
            if let JobEvent::Finished(result) = self.next_event().await {
                return result;
            }
        }
    }

    /// Cancels the job.
    ///
    /// # Errors
    /// Transport errors.
    pub async fn cancel(&self) -> Result<()> {
        self.client
            .connection
            .call_method(None::<&str>, &self.path, Some(JOB_INTERFACE), "Cancel", &())
            .await?;
        Ok(())
    }

    async fn fetch(&self) -> Result<Results> {
        let reply = self
            .client
            .connection
            .call_method(
                None::<&str>,
                &self.path,
                Some(JOB_INTERFACE),
                "GetResult",
                &(),
            )
            .await?;
        let (code, r) = reply
            .body()
            .deserialize::<(u32, HashMap<String, OwnedValue>)>()
            .map_err(|e| Error::Protocol(e.to_string()))?;
        job_result(code, Results(r))
    }
}

fn job_result(code: u32, results: Results) -> Result<Results> {
    match code {
        0 => Ok(results),
        1 => Err(Error::Cancelled),
        _ => Err(Error::from_parts(
            &results.string("error").unwrap_or_else(|| "Internal".into()),
            &results.string("message").unwrap_or_default(),
            &results,
        )),
    }
}

/// Parses a benchmark result, defaulting missing or invalid fields.
pub fn benchmark_result(r: &Results) -> BenchmarkResult {
    BenchmarkResult {
        runtime: r.string("runtime").unwrap_or_default(),
        model: r.string("model").unwrap_or_default(),
        ok: r.bool("ok").unwrap_or(false),
        load_ms: r.u32("load_ms").unwrap_or(0),
        first_result_ms: r.u32("first_result_ms").unwrap_or(0),
        total_ms: r.u32("total_ms").unwrap_or(0),
        peak_memory_mib: r.u32("peak_memory_mib").unwrap_or(0),
        throughput: r.f64("throughput").unwrap_or(0.0),
        unit: r.string("unit").unwrap_or_default(),
    }
}

/// The Settings control client.
#[derive(Debug, Clone)]
pub struct Control {
    client: Client,
}

type Dict = HashMap<String, OwnedValue>;

impl Control {
    /// Opens a trusted channel and uses it for control.
    ///
    /// # Errors
    /// [`Error::Denied`] unless this process is Settings or the Shell.
    pub async fn connect() -> Result<Self> {
        Ok(Self {
            client: Client::trusted().await?,
        })
    }

    /// Uses an existing trusted client.
    ///
    /// # Errors
    /// [`Error::Denied`] for a bus (untrusted) client.
    pub fn from_client(client: Client) -> Result<Self> {
        if !client.is_trusted() {
            return Err(Error::Denied);
        }
        Ok(Self { client })
    }

    /// The underlying client, for the public capability calls.
    pub fn client(&self) -> &Client {
        &self.client
    }

    async fn call<B, R>(&self, method: &str, body: &B) -> Result<R>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
        R: for<'d> serde::Deserialize<'d> + zbus::zvariant::Type,
    {
        let reply = self
            .client
            .connection
            .call_method(None::<&str>, OBJECT_PATH, Some(INTERFACE), method, body)
            .await?;
        reply
            .body()
            .deserialize::<R>()
            .map_err(|e| Error::Protocol(e.to_string()))
    }

    async fn job_call<B>(&self, method: &str, body: &B) -> Result<Job>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
    {
        let rule = MatchRule::builder()
            .msg_type(MessageType::Signal)
            .interface(JOB_INTERFACE)?
            .build();
        let stream = MessageStream::for_match_rule(rule, &self.client.connection, Some(64)).await?;
        let path: OwnedObjectPath = self.call(method, body).await?;
        Ok(Job {
            client: self.client.clone(),
            path,
            stream,
            finished: false,
        })
    }

    /// Lists services with their selected model and runtime.
    ///
    /// # Errors
    /// Transport or authorization errors.
    pub async fn services(&self) -> Result<Vec<Service>> {
        let raw: Vec<Dict> = self.call("ListServices", &()).await?;
        Ok(raw
            .into_iter()
            .map(|d| {
                let r = Results(d);
                Service {
                    id: r.string("id").unwrap_or_default(),
                    title: r.string("title").unwrap_or_default(),
                    state: r.string("state").unwrap_or_default(),
                    enabled: r.bool("enabled").unwrap_or(true),
                    model: r.string("model").unwrap_or_default(),
                    runtime: r.string("runtime").unwrap_or_default(),
                    runtimes: r
                        .list("runtimes")
                        .into_iter()
                        .map(|x| Runtime {
                            id: x.string("id").unwrap_or_default(),
                            available: x.bool("available").unwrap_or(false),
                            qualified: x.bool("qualified").unwrap_or(false),
                            selected: x.bool("selected").unwrap_or(false),
                        })
                        .collect(),
                    resident: r.bool("resident").unwrap_or(false),
                    memory_mib: r.u32("memory_mib").unwrap_or(0),
                    languages: r.strings("languages"),
                }
            })
            .collect())
    }

    /// Installed and downloadable models, optionally for one service.
    ///
    /// # Errors
    /// Transport or authorization errors.
    pub async fn models(&self, service: Option<&str>) -> Result<Vec<Model>> {
        let mut options: HashMap<&str, Value<'_>> = HashMap::new();
        if let Some(service) = service {
            options.insert("service", Value::from(service));
        }
        let raw: Vec<Dict> = self.call("ListModels", &(options,)).await?;
        Ok(raw.into_iter().map(|d| model(&Results(d))).collect())
    }

    /// Uses an installed model for a service.
    ///
    /// # Errors
    /// `NotInstalled` or `Unsupported`.
    pub async fn select_model(&self, service: &str, model: &str) -> Result<()> {
        self.call::<_, ()>("SelectModel", &(service, model)).await
    }

    /// Starts a job to download and register a catalog model.
    ///
    /// # Errors
    /// Fails for an unknown model. On a metered network, set `allow_metered`.
    pub async fn install_model(
        &self,
        model: &str,
        select: bool,
        allow_metered: bool,
    ) -> Result<Job> {
        let mut options: HashMap<&str, Value<'_>> = HashMap::new();
        options.insert("select", Value::from(select));
        if allow_metered {
            options.insert("allow_metered", Value::from(true));
        }
        self.job_call("InstallModel", &(model, options)).await
    }

    /// Registers a model file or folder the user picked.
    ///
    /// # Errors
    /// `InvalidInput` when verification fails.
    pub async fn add_local_model(
        &self,
        file: BorrowedFd<'_>,
        service: &str,
        title: Option<&str>,
        sha256: Option<&str>,
        select: bool,
    ) -> Result<Model> {
        let mut options: HashMap<&str, Value<'_>> = HashMap::new();
        if let Some(title) = title {
            options.insert("title", Value::from(title));
        }
        if let Some(sha256) = sha256 {
            options.insert("sha256", Value::from(sha256));
        }
        options.insert("select", Value::from(select));
        let fd = zbus::zvariant::Fd::from(file.as_fd());
        let raw: Dict = self.call("AddLocalModel", &(fd, service, options)).await?;
        Ok(model(&Results(raw)))
    }

    /// Removes a catalog or user model.
    ///
    /// # Errors
    /// `Unsupported` for system models.
    pub async fn remove_model(&self, model: &str) -> Result<()> {
        self.call::<_, ()>("RemoveModel", &(model,)).await
    }

    /// Chooses a service's runtime (`auto` for the policy choice).
    ///
    /// # Errors
    /// `Unsupported` for a runtime that is not installed.
    pub async fn set_runtime(&self, service: &str, runtime: &str) -> Result<()> {
        self.call::<_, ()>("SetRuntime", &(service, runtime)).await
    }

    /// Turns a service off or on.
    ///
    /// # Errors
    /// Transport or authorization errors.
    pub async fn set_service_enabled(&self, service: &str, enabled: bool) -> Result<()> {
        self.call::<_, ()>("SetServiceEnabled", &(service, enabled))
            .await
    }

    /// Starts a benchmark job for the given or selected model. Parse the result
    /// with [`benchmark_result`].
    ///
    /// # Errors
    /// Returns the service's error if it rejects the job.
    pub async fn benchmark(
        &self,
        service: &str,
        runtime: &str,
        model: Option<&str>,
    ) -> Result<Job> {
        let mut options: HashMap<&str, Value<'_>> = HashMap::new();
        if let Some(model) = model {
            options.insert("model", Value::from(model));
        }
        self.job_call("Benchmark", &(service, runtime, options))
            .await
    }

    /// Reads the memory policy.
    ///
    /// # Errors
    /// Transport or authorization errors.
    pub async fn memory_policy(&self) -> Result<MemoryPolicy> {
        let raw: Dict = self.call("GetMemoryPolicy", &()).await?;
        Ok(memory_policy(&Results(raw)))
    }

    /// Changes the memory policy.
    ///
    /// # Errors
    /// `InvalidInput` outside the allowed range; `Busy` for a stale revision.
    pub async fn set_memory_policy(
        &self,
        changes: &MemoryChanges,
        revision: &str,
    ) -> Result<MemoryPolicy> {
        let mut map: HashMap<&str, Value<'_>> = HashMap::new();
        if let Some(v) = changes.cap_mib {
            map.insert("cap_mib", Value::from(v));
        }
        if let Some(v) = changes.gpu_cap_mib {
            map.insert("gpu_cap_mib", Value::from(v));
        }
        if let Some(v) = changes.idle_unload_seconds {
            map.insert("idle_unload_seconds", Value::from(v));
        }
        let raw: Dict = self.call("SetMemoryPolicy", &(map, revision)).await?;
        Ok(memory_policy(&Results(raw)))
    }

    /// Remembered Flatpak grants.
    ///
    /// # Errors
    /// Transport or authorization errors.
    pub async fn grants(&self) -> Result<Vec<Grant>> {
        let raw: Vec<Dict> = self.call("ListGrants", &()).await?;
        Ok(raw
            .into_iter()
            .map(|d| {
                let r = Results(d);
                Grant {
                    app_id: r.string("app_id").unwrap_or_default(),
                    capability: r.string("capability").unwrap_or_default(),
                    granted: r.bool("granted").unwrap_or(false),
                    last_used_unix: r.u64("last_used_unix").unwrap_or(0),
                }
            })
            .collect())
    }

    /// Forgets a grant and cancels the app's work for that capability.
    ///
    /// # Errors
    /// Transport or authorization errors.
    pub async fn revoke_grant(&self, app_id: &str, capability: &str) -> Result<()> {
        self.call::<_, ()>("RevokeGrant", &(app_id, capability))
            .await
    }

    /// Session activity.
    ///
    /// # Errors
    /// Transport or authorization errors.
    pub async fn activity(&self) -> Result<Vec<Activity>> {
        let raw: Vec<Dict> = self.call("GetActivity", &()).await?;
        Ok(raw
            .into_iter()
            .map(|d| {
                let r = Results(d);
                Activity {
                    app_id: r.string("app_id").unwrap_or_default(),
                    title: r.string("title").unwrap_or_default(),
                    capability: r.string("capability").unwrap_or_default(),
                    requests: r.u32("requests").unwrap_or(0),
                    failures: r.u32("failures").unwrap_or(0),
                    last_unix: r.u64("last_unix").unwrap_or(0),
                }
            })
            .collect())
    }

    /// Streams the control sections that changed, such as models or memory.
    ///
    /// # Errors
    /// Transport errors.
    pub async fn changes(&self) -> Result<impl futures_util::Stream<Item = Vec<String>> + use<>> {
        let rule = MatchRule::builder()
            .msg_type(MessageType::Signal)
            .interface(INTERFACE)?
            .member("Changed")?
            .build();
        let stream = MessageStream::for_match_rule(rule, &self.client.connection, Some(16)).await?;
        Ok(stream.filter_map(|m| async move { m.ok()?.body().deserialize::<Vec<String>>().ok() }))
    }
}

fn model(r: &Results) -> Model {
    Model {
        id: r.string("id").unwrap_or_default(),
        title: r.string("title").unwrap_or_default(),
        services: r.strings("services"),
        installed: r.bool("installed").unwrap_or(false),
        downloadable: r.bool("downloadable").unwrap_or(false),
        source: r.string("source").unwrap_or_default(),
        selected_for: r.strings("selected_for"),
        bytes: r.u64("bytes").unwrap_or(0),
        memory_mib: r.u32("memory_mib").unwrap_or(0),
        license: r.string("license").unwrap_or_default(),
        license_url: r.string("license_url").unwrap_or_default(),
        attribution: r.string("attribution").unwrap_or_default(),
        runtimes: r.strings("runtimes"),
        languages: r.strings("languages"),
        quality: r.string("quality").unwrap_or_default(),
        removable: r.bool("removable").unwrap_or(false),
    }
}

fn memory_policy(r: &Results) -> MemoryPolicy {
    MemoryPolicy {
        revision: r.string("revision").unwrap_or_default(),
        cap_mib: r.u32("cap_mib").unwrap_or(0),
        default_cap_mib: r.u32("default_cap_mib").unwrap_or(0),
        min_cap_mib: r.u32("min_cap_mib").unwrap_or(0),
        safe_max_cap_mib: r.u32("safe_max_cap_mib").unwrap_or(0),
        ram_total_mib: r.u32("ram_total_mib").unwrap_or(0),
        ram_available_mib: r.u32("ram_available_mib").unwrap_or(0),
        gpus: r
            .list("gpus")
            .into_iter()
            .map(|g| Gpu {
                name: g.string("name").unwrap_or_default(),
                vram_total_mib: g.u32("vram_total_mib").unwrap_or(0),
                vram_free_mib: g.u32("vram_free_mib").unwrap_or(0),
                unified: g.bool("unified").unwrap_or(false),
            })
            .collect(),
        gpu_cap_mib: r.u32("gpu_cap_mib").unwrap_or(0),
        gpu_safe_max_mib: r.u32("gpu_safe_max_mib").unwrap_or(0),
        used_mib: r.u32("used_mib").unwrap_or(0),
        idle_unload_seconds: r.u32("idle_unload_seconds").unwrap_or(0),
        idle_unload_min: r.u32("idle_unload_min").unwrap_or(0),
        idle_unload_max: r.u32("idle_unload_max").unwrap_or(0),
    }
}
