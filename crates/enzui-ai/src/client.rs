//! The connection to `org.enzimos.AI1` and the request lifecycle.
use crate::error::{Error, Result};
use crate::input::{Audio, Image, PixelFormat};
use crate::types::{self, Capabilities, Rect};
use crate::values::Results;
use futures_util::StreamExt;
use std::collections::HashMap;
use std::os::fd::{AsFd, OwnedFd};
use std::time::Duration;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{Connection, MatchRule, MessageStream, message::Type as MessageType};

/// Well-known bus name.
pub const BUS_NAME: &str = "org.enzimos.AI1";
/// Main object path.
pub const OBJECT_PATH: &str = "/org/enzimos/AI1";
pub(crate) const REQUEST_PREFIX: &str = "/org/enzimos/AI1/request";
pub(crate) const REQUEST_INTERFACE: &str = "org.enzimos.AI1.Request";
/// Environment variable naming a launcher-issued trusted channel descriptor.
pub const CHANNEL_FD_ENV: &str = "ENZIMOS_AI_CHANNEL_FD";

/// Request options (`a{sv}`).
///
/// The service rejects unknown keys with [`Error::Unsupported`].
#[derive(Debug, Default)]
pub struct Options(HashMap<String, OwnedValue>);

macro_rules! option_setter {
    ($(#[$doc:meta])* $name:ident, $key:literal, $ty:ty) => {
        $(#[$doc])*
        #[must_use]
        pub fn $name(self, value: $ty) -> Self {
            self.set($key, value)
        }
    };
}

impl Options {
    /// Empty options.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets an option when its value can be represented as an owned D-Bus value.
    #[must_use]
    pub fn set<'a>(mut self, key: &str, value: impl Into<Value<'a>>) -> Self {
        if let Ok(value) = OwnedValue::try_from(value.into()) {
            self.0.insert(key.to_owned(), value);
        }
        self
    }

    /// Sets the whole-request timeout in milliseconds, saturating at `u32::MAX`.
    #[must_use]
    pub fn timeout(self, timeout: Duration) -> Self {
        let ms = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX);
        self.set("timeout_ms", ms)
    }

    option_setter!(
        /// Advisory: keep the model loaded for up to this many seconds.
        keep_warm_seconds, "keep_warm_seconds", u32);
    option_setter!(
        /// `wayland:HANDLE` from xdg-foreign, to place a consent prompt.
        parent_window, "parent_window", &str);
    option_setter!(
        /// BCP 47 language tag or `"auto"` for transcription.
        language, "language", &str);
    option_setter!(
        /// Voice id for speech.
        voice, "voice", &str);
    option_setter!(
        /// Speaking rate, 0.5..2.0.
        rate, "rate", f64);
    option_setter!(
        /// Detection or label threshold, 0..1.
        threshold, "threshold", f64);
    option_setter!(
        /// Maximum results for detection or labels.
        max_results, "max_results", u32);
    option_setter!(
        /// Include timed segments in a transcript.
        timestamps, "timestamps", bool);
    option_setter!(
        /// Crop a cutout to the subject.
        crop, "crop", bool);

    /// OCR: return words as well as lines.
    #[must_use]
    pub fn words(self) -> Self {
        self.set("level", "words")
    }

    /// Embeddings: the texts are search queries.
    #[must_use]
    pub fn query(self) -> Self {
        self.set("kind", "query")
    }

    /// Restrict image processing to a region in image pixels.
    #[must_use]
    pub fn region(self, rect: Rect) -> Self {
        self.set("region", (rect.x, rect.y, rect.width, rect.height))
    }

    /// Segmentation prompts: each box selects the object it frames.
    #[must_use]
    pub fn boxes(self, boxes: &[Rect]) -> Self {
        let boxes: Vec<(i32, i32, i32, i32)> = boxes
            .iter()
            .map(|r| (r.x, r.y, r.width, r.height))
            .collect();
        self.set("boxes", boxes)
    }

    /// Segmentation prompts: points on the object to select.
    #[must_use]
    pub fn points(self, points: &[(i32, i32)]) -> Self {
        self.set("points", points.to_vec())
    }

    /// Segmentation prompts: points that are not part of the object.
    #[must_use]
    pub fn background_points(self, points: &[(i32, i32)]) -> Self {
        self.set("background", points.to_vec())
    }

    /// Background removal output: `"cutout"`, `"mask"` or `"both"`.
    #[must_use]
    pub fn output(self, output: &str) -> Self {
        self.set("output", output)
    }

    fn with_image(mut self, image: &Image) -> Self {
        if let Some((format, width, height, stride)) = image.raw {
            let format = match format {
                PixelFormat::Rgba8 => "rgba8",
                PixelFormat::Bgra8 => "bgra8",
            };
            self = self
                .set("format", format)
                .set("width", width)
                .set("height", height)
                .set("stride", stride);
        }
        self
    }

    fn with_token(mut self) -> (Self, String) {
        let token = match self
            .0
            .get("handle_token")
            .and_then(|v| v.downcast_ref::<String>().ok())
        {
            Some(token) => token,
            None => {
                let token = format!("enzui_ai_{}", next_token());
                self = self.set("handle_token", token.as_str());
                token
            }
        };
        (self, token)
    }
}

fn next_token() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let pid = u64::from(std::process::id());
    (pid << 32) | NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Progress of a running request.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    /// `queued`, `consent`, `loading` or `running`.
    pub phase: String,
    /// 0..1 within the phase, or negative when unknown.
    pub fraction: f64,
}

/// What a request reported.
#[derive(Debug)]
pub enum Event<T> {
    /// A progress update.
    Progress(Progress),
    /// The terminal result.
    Done(Result<T>),
}

/// A submitted request.
///
/// Dropping an unfinished request asks the service to cancel it when a Tokio
/// runtime is active. The service also cancels a caller's requests when the
/// caller leaves the bus.
pub struct Pending<T> {
    client: Client,
    path: OwnedObjectPath,
    sender: Option<zbus::names::OwnedUniqueName>,
    stream: MessageStream,
    parse: fn(Results) -> Result<T>,
    finished: bool,
}

impl<T> std::fmt::Debug for Pending<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pending")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl<T> Pending<T> {
    /// The request object path.
    pub fn path(&self) -> &str {
        self.path.as_str()
    }

    /// Waits for progress or [`Event::Done`], which carries the terminal result.
    pub async fn next_event(&mut self) -> Event<T> {
        self.next_event_with_text(&mut |_| {}).await
    }

    async fn next_event_with_text(
        &mut self,
        partial: &mut (impl FnMut(String) + Send),
    ) -> Event<T> {
        if self.finished {
            return Event::Done(Err(Error::Protocol("request already finished".into())));
        }
        while let Some(message) = self.stream.next().await {
            let Ok(message) = message else { continue };
            let header = message.header();
            if header.path().map(zbus::zvariant::ObjectPath::as_str) != Some(self.path.as_str()) {
                continue;
            }
            if self
                .sender
                .as_ref()
                .is_some_and(|sender| header.sender() != Some(sender.inner()))
            {
                continue;
            }
            match header.member().map(zbus::names::MemberName::as_str) {
                Some("Progress") => {
                    if let Ok((phase, fraction)) = message.body().deserialize::<(String, f64)>() {
                        return Event::Progress(Progress { phase, fraction });
                    }
                }
                Some("PartialText") => {
                    if let Ok(text) = message.body().deserialize::<String>() {
                        partial(text);
                    }
                }
                Some("Response") => {
                    self.finished = true;
                    return Event::Done(
                        match message
                            .body()
                            .deserialize::<(u32, HashMap<String, OwnedValue>)>()
                        {
                            Ok((code, results)) => finish(code, Results(results), self.parse),
                            Err(e) => Err(Error::Protocol(e.to_string())),
                        },
                    );
                }
                _ => {}
            }
        }
        self.finished = true;
        Event::Done(self.fetch_result().await)
    }

    /// Waits for the result.
    ///
    /// # Errors
    /// Returns the request's error.
    pub async fn result(mut self) -> Result<T> {
        loop {
            if let Event::Done(result) = self.next_event().await {
                return result;
            }
        }
    }

    /// Cancels the request idempotently.
    ///
    /// # Errors
    /// Fails on transport errors.
    pub async fn cancel(&self) -> Result<()> {
        self.client
            .connection
            .call_method(
                self.client.destination(),
                &self.path,
                Some(REQUEST_INTERFACE),
                "Cancel",
                &(),
            )
            .await?;
        Ok(())
    }

    async fn fetch_result(&self) -> Result<T> {
        let reply = self
            .client
            .connection
            .call_method(
                self.client.destination(),
                &self.path,
                Some(REQUEST_INTERFACE),
                "GetResult",
                &(),
            )
            .await?;
        let (code, results) = reply
            .body()
            .deserialize::<(u32, HashMap<String, OwnedValue>)>()
            .map_err(|e| Error::Protocol(e.to_string()))?;
        finish(code, Results(results), self.parse)
    }
}

impl Pending<crate::text::Transformation> {
    /// Waits for the final transformation and passes each received preview to `partial`.
    /// Display previews as untrusted plain text.
    ///
    /// # Errors
    /// Returns the request's error.
    pub async fn result_with_partials(
        mut self,
        mut partial: impl FnMut(String) + Send,
    ) -> Result<crate::text::Transformation> {
        loop {
            if let Event::Done(result) = self.next_event_with_text(&mut partial).await {
                return result;
            }
        }
    }
}

impl<T> Drop for Pending<T> {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let connection = self.client.connection.clone();
        let destination = self.client.destination().map(str::to_owned);
        let path = self.path.clone();
        runtime.spawn(async move {
            let _ = connection
                .call_method(
                    destination.as_deref(),
                    &path,
                    Some(REQUEST_INTERFACE),
                    "Cancel",
                    &(),
                )
                .await;
        });
    }
}

fn finish<T>(code: u32, mut results: Results, parse: fn(Results) -> Result<T>) -> Result<T> {
    match code {
        0 => parse(results),
        1 => Err(Error::Cancelled),
        _ => {
            let name = results.string("error").unwrap_or_else(|| "Internal".into());
            let message = results.string("message").unwrap_or_default();
            results.0.remove("error");
            Err(Error::from_parts(&name, &message, &results))
        }
    }
}

/// A connection to the local AI service.
#[derive(Debug, Clone)]
pub struct Client {
    pub(crate) connection: Connection,
    trusted: bool,
}

impl Client {
    /// Connects through the session bus, as apps do.
    ///
    /// # Errors
    /// Fails when the session bus is unreachable.
    pub async fn session() -> Result<Self> {
        Ok(Self {
            connection: Connection::session().await?,
            trusted: false,
        })
    }

    /// Uses an existing bus connection.
    pub fn with_connection(connection: Connection) -> Self {
        let trusted = !connection.is_bus();
        Self {
            connection,
            trusted,
        }
    }

    /// Opens a trusted channel for the Shell, Settings or Dictation.
    ///
    /// Takes the launcher-issued descriptor from `ENZIMOS_AI_CHANNEL_FD`
    /// once per process; otherwise connects to
    /// `$XDG_RUNTIME_DIR/enzimos-ai/trusted.sock`, where the broker verifies
    /// this executable. The role comes from the broker, never the client.
    ///
    /// # Errors
    /// [`Error::Denied`] when the broker refuses this process.
    pub async fn trusted() -> Result<Self> {
        let stream = match crate::channel::take_launcher_channel()? {
            Some(stream) => stream,
            None => crate::channel::connect_verified().await?,
        };
        let connection = zbus::connection::Builder::unix_stream(stream)
            .p2p()
            .build()
            .await
            .map_err(|_| Error::Denied)?;
        Ok(Self {
            connection,
            trusted: true,
        })
    }

    /// Whether this is a trusted peer-to-peer channel.
    pub fn is_trusted(&self) -> bool {
        self.trusted
    }

    pub(crate) fn destination(&self) -> Option<&str> {
        (!self.trusted).then_some(BUS_NAME)
    }

    fn request_namespace(&self) -> String {
        match self.connection.unique_name().filter(|_| !self.trusted) {
            Some(name) => format!(
                "{REQUEST_PREFIX}/{}",
                name.as_str().trim_start_matches(':').replace('.', "_")
            ),
            None => REQUEST_PREFIX.to_owned(),
        }
    }

    /// Lists capabilities and their state. Loads no model.
    ///
    /// # Errors
    /// Fails when the service is unavailable.
    pub async fn capabilities(&self) -> Result<Capabilities> {
        let reply = self
            .connection
            .call_method(
                self.destination(),
                OBJECT_PATH,
                Some("org.enzimos.AI1.Capabilities"),
                "GetCapabilities",
                &(HashMap::<String, OwnedValue>::new(),),
            )
            .await?;
        let raw = reply
            .body()
            .deserialize::<HashMap<String, HashMap<String, OwnedValue>>>()
            .map_err(|e| Error::Protocol(e.to_string()))?;
        Ok(types::capabilities(raw))
    }

    /// Asks the service to retain a model for up to 300 seconds. Zero clears the hint.
    ///
    /// # Errors
    /// Fails on transport errors.
    pub async fn keep_warm(&self, capability: &str, seconds: u32) -> Result<()> {
        self.connection
            .call_method(
                self.destination(),
                OBJECT_PATH,
                Some("org.enzimos.AI1.Capabilities"),
                "KeepWarm",
                &(capability, seconds),
            )
            .await?;
        Ok(())
    }

    async fn submit<T, B>(
        &self,
        interface: &str,
        method: &str,
        body: &B,
        parse: fn(Results) -> Result<T>,
    ) -> Result<(Pending<T>, zbus::Message)>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
    {
        let rule = MatchRule::builder()
            .msg_type(MessageType::Signal)
            .interface(REQUEST_INTERFACE)?
            .path_namespace(self.request_namespace())?
            .build();
        let stream = MessageStream::for_match_rule(rule, &self.connection, Some(64)).await?;
        let reply = self
            .connection
            .call_method(
                self.destination(),
                OBJECT_PATH,
                Some(interface),
                method,
                body,
            )
            .await?;
        let path = {
            let body = reply.body();
            let path: OwnedObjectPath =
                match body.deserialize::<(OwnedObjectPath, zbus::zvariant::OwnedFd)>() {
                    Ok((path, _)) => path,
                    Err(_) => body
                        .deserialize::<OwnedObjectPath>()
                        .map_err(|e| Error::Protocol(e.to_string()))?,
                };
            path
        };
        Ok((
            Pending {
                client: self.clone(),
                path,
                sender: reply.header().sender().map(|name| name.to_owned().into()),
                stream,
                parse,
                finished: false,
            },
            reply,
        ))
    }

    /// Recognizes text in an image.
    ///
    /// # Errors
    /// Fails when the request is refused up front.
    pub async fn ocr(&self, image: Image, options: Options) -> Result<Pending<types::OcrPage>> {
        let (options, _) = options.with_image(&image).with_token();
        let fd = zbus::zvariant::Fd::from(image.fd.as_fd());
        Ok(self
            .submit(
                "org.enzimos.AI1.OCR",
                "Recognize",
                &(fd, options.0),
                types::ocr_page,
            )
            .await?
            .0)
    }

    /// Embeds texts, choosing descriptor output above 64 inputs unless overridden.
    ///
    /// # Errors
    /// Fails when the request is refused up front.
    pub async fn embed_text(
        &self,
        texts: &[&str],
        options: Options,
    ) -> Result<Pending<types::Embeddings>> {
        let mut options = options.with_token().0;
        if texts.len() > 64 && !options.0.contains_key("output") {
            options = options.set("output", "fd");
        }
        Ok(self
            .submit(
                "org.enzimos.AI1.Embeddings",
                "EmbedText",
                &(texts, options.0),
                types::embeddings,
            )
            .await?
            .0)
    }

    /// Starts a local Writing Tools request.
    ///
    /// # Errors
    /// Fails when the request is refused up front.
    pub async fn transform(
        &self,
        text: &str,
        kind: crate::text::Kind,
        options: Options,
    ) -> Result<Pending<crate::text::Transformation>> {
        let options = options.with_token().0;
        Ok(self
            .submit(
                "org.enzimos.AI1.Text",
                "Transform",
                &(text, kind.as_str(), options.0),
                crate::text::parse,
            )
            .await?
            .0)
    }

    /// Synthesizes speech. Returns the request and the read end of the PCM
    /// pipe (mono s16le at 24 kHz). Read it promptly; closing it cancels.
    ///
    /// # Errors
    /// Fails when the request is refused up front.
    pub async fn synthesize(
        &self,
        text: &str,
        options: Options,
    ) -> Result<(Pending<types::SpeechDone>, OwnedFd)> {
        let options = options.with_token().0;
        let (pending, reply) = self
            .submit(
                "org.enzimos.AI1.Speech",
                "Synthesize",
                &(text, options.0),
                types::speech_done,
            )
            .await?;
        let (_, fd) = reply
            .body()
            .deserialize::<(OwnedObjectPath, zbus::zvariant::OwnedFd)>()
            .map_err(|e| Error::Protocol(e.to_string()))?;
        Ok((pending, OwnedFd::from(fd)))
    }

    /// Lists voices.
    ///
    /// # Errors
    /// Fails when the service is unavailable.
    pub async fn voices(&self) -> Result<Vec<types::Voice>> {
        let reply = self
            .connection
            .call_method(
                self.destination(),
                OBJECT_PATH,
                Some("org.enzimos.AI1.Speech"),
                "ListVoices",
                &(HashMap::<String, OwnedValue>::new(),),
            )
            .await?;
        let raw = reply
            .body()
            .deserialize::<Vec<HashMap<String, OwnedValue>>>()
            .map_err(|e| Error::Protocol(e.to_string()))?;
        Ok(raw.into_iter().map(|r| types::voice(&Results(r))).collect())
    }

    /// Transcribes audio.
    ///
    /// # Errors
    /// Fails when the request is refused up front.
    pub async fn transcribe(
        &self,
        audio: Audio,
        options: Options,
    ) -> Result<Pending<types::Transcript>> {
        let mut options = options.with_token().0;
        if let Some((rate, channels)) = audio.raw {
            options = options
                .set("format", "s16le")
                .set("sample_rate", rate)
                .set("channels", channels);
        }
        let fd = zbus::zvariant::Fd::from(audio.fd.as_fd());
        Ok(self
            .submit(
                "org.enzimos.AI1.Transcription",
                "Transcribe",
                &(fd, options.0),
                types::transcript,
            )
            .await?
            .0)
    }

    /// Translates texts into the target BCP 47 language. Set the `source` option
    /// with [`Options::set`] to override the source language.
    ///
    /// # Errors
    /// Fails when the request is refused up front.
    pub async fn translate(
        &self,
        texts: &[&str],
        target: &str,
        options: Options,
    ) -> Result<Pending<types::Translation>> {
        let options = options.with_token().0;
        Ok(self
            .submit(
                "org.enzimos.AI1.Translation",
                "Translate",
                &(texts, target, options.0),
                types::translation,
            )
            .await?
            .0)
    }

    /// Detects objects in an image.
    ///
    /// # Errors
    /// Fails when the request is refused up front.
    pub async fn detect(
        &self,
        image: Image,
        options: Options,
    ) -> Result<Pending<types::Detections>> {
        let (options, _) = options.with_image(&image).with_token();
        let fd = zbus::zvariant::Fd::from(image.fd.as_fd());
        Ok(self
            .submit(
                "org.enzimos.AI1.Vision",
                "Detect",
                &(fd, options.0),
                types::detections,
            )
            .await?
            .0)
    }

    /// Labels what an image shows.
    ///
    /// # Errors
    /// Fails when the request is refused up front.
    pub async fn labels(&self, image: Image, options: Options) -> Result<Pending<types::Labels>> {
        let (options, _) = options.with_image(&image).with_token();
        let fd = zbus::zvariant::Fd::from(image.fd.as_fd());
        Ok(self
            .submit(
                "org.enzimos.AI1.Vision",
                "Labels",
                &(fd, options.0),
                types::labels,
            )
            .await?
            .0)
    }

    /// Cuts the subject out of an image.
    ///
    /// # Errors
    /// Fails when the request is refused up front.
    pub async fn remove_background(
        &self,
        image: Image,
        options: Options,
    ) -> Result<Pending<types::Cutout>> {
        let (options, _) = options.with_image(&image).with_token();
        let fd = zbus::zvariant::Fd::from(image.fd.as_fd());
        Ok(self
            .submit(
                "org.enzimos.AI1.Image",
                "RemoveBackground",
                &(fd, options.0),
                types::cutout,
            )
            .await?
            .0)
    }

    /// Selects objects in an image by box or point prompts
    /// ([`Options::boxes`], [`Options::points`]).
    ///
    /// # Errors
    /// Fails when the request is refused up front.
    pub async fn segment(
        &self,
        image: Image,
        options: Options,
    ) -> Result<Pending<types::Selection>> {
        let (options, _) = options.with_image(&image).with_token();
        let fd = zbus::zvariant::Fd::from(image.fd.as_fd());
        Ok(self
            .submit(
                "org.enzimos.AI1.Image",
                "Segment",
                &(fd, options.0),
                types::selection,
            )
            .await?
            .0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segmentation_prompts_use_the_service_signatures() {
        let options = Options::new()
            .boxes(&[Rect {
                x: 1,
                y: 2,
                width: 3,
                height: 4,
            }])
            .points(&[(5, 6)])
            .background_points(&[(7, 8)]);
        let signature = |key: &str| options.0[key].value_signature().to_string();
        assert_eq!(signature("boxes"), "a(iiii)");
        assert_eq!(signature("points"), "a(ii)");
        assert_eq!(signature("background"), "a(ii)");
    }
}
