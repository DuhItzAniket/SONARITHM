// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Live streams in the app core (B06-T05; A11Y-16, ADR-0012).
//!
//! A stream opens in two steps. `stream_offer` describes a source and returns a one-time
//! token; nothing connects. `stream_connect` with that token is the user's approval, so
//! the host sends it only from the consent prompt, and one approval opens one connection
//! (`sonarithm_stream::Consent`).
//!
//! Open streams live on the transport's control thread ([`LiveStreams`]). Every tick it
//! turns connection changes into stream events, passes them through SONOTRACE's
//! [`RateLimiter`] (at most one notice per stream every 5 s, summed up; errors and alarms
//! never dropped) and hands the notices to the speech sequencer as stream announcements.
//! Each stream can be paused, resumed, hidden and stopped at any time.
//!
//! The connection itself is opened by a [`StreamConnector`]: `sonarithm_stream::connect`
//! unless the host supplies another. Tests supply a recording one to prove that
//! `stream_offer` never connects and `stream_connect` connects exactly once, without
//! touching any network (B06-T06).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sonarithm_audaxis::announce::{Announcement, Class};
use sonarithm_core::Seconds;
use sonarithm_i18n::{Args, Localizer};
use sonarithm_sonotrace::rate_limit::{EventKind, Notice, RateLimiter, StreamEvent, StreamState};
use sonarithm_stream::{Connection, ConnectionState, Consent, Endpoint, Options, StreamError};

use crate::alarms::LiveAlarm;
use crate::codes;
use crate::ipc::{IpcError, StreamConnection, StreamInfo, StreamNotices};
use crate::listen::Arrivals;

/// Rows a stream keeps: memory stays bounded at any rate (PB-11), and at 1 kHz this is
/// 100 s of history. Live playback compiles only the spec's `window` of it (B06-T07).
pub(crate) const STREAM_ROWS: u64 = 100_000;

/// Opens an approved stream (ADR-0012): `sonarithm_stream::connect` by default. The app
/// core calls it only from `stream_connect`, with the consent the user's confirmation of
/// one offer made, so a recording connector in a test sees exactly the connections the
/// user approved and nothing from `stream_offer` (B06-T06).
///
/// A file to follow is resolved by it too, and also only in `stream_connect`: resolving a
/// network path (`\\host\share\…`) contacts that host, so `stream_offer` checks the path's
/// text alone (B06-T06 review).
#[derive(Clone)]
pub struct StreamConnector {
    connect: Arc<Connect>,
    resolve: Arc<Resolve>,
}

type Connect = dyn Fn(Consent, Options) -> Result<Connection, StreamError> + Send + Sync;
type Resolve = dyn Fn(&Path) -> std::io::Result<PathBuf> + Send + Sync;

impl StreamConnector {
    /// A connector that opens streams with `connect` and resolves files to follow on the
    /// filesystem (their folder canonicalised).
    pub fn new(
        connect: impl Fn(Consent, Options) -> Result<Connection, StreamError> + Send + Sync + 'static,
    ) -> Self {
        Self {
            connect: Arc::new(connect),
            resolve: Arc::new(resolve_file),
        }
    }

    /// Resolves files to follow with `resolve` instead: an absolute path the user chose, to
    /// the path to open.
    #[must_use]
    pub fn with_resolver(
        mut self,
        resolve: impl Fn(&Path) -> std::io::Result<PathBuf> + Send + Sync + 'static,
    ) -> Self {
        self.resolve = Arc::new(resolve);
        self
    }

    /// Opens the stream the user approved.
    pub(crate) fn connect(
        &self,
        consent: Consent,
        options: Options,
    ) -> Result<Connection, StreamError> {
        (self.connect)(consent, options)
    }

    /// The endpoint to open for an approved one: a file to follow resolved, anything else
    /// as it is.
    ///
    /// # Errors
    ///
    /// `SNR-APP-071` when a file to follow is not in an existing folder.
    pub(crate) fn resolve(&self, endpoint: Endpoint) -> Result<Endpoint, IpcError> {
        let Endpoint::Tail { path } = &endpoint else {
            return Ok(endpoint);
        };
        let resolved = (self.resolve)(path).map_err(|_| refused(IN_A_FOLDER))?;
        Endpoint::from_parts("tail", None, None, None, Some(&resolved.to_string_lossy()))
            .map_err(|err| refused(&err.to_string()))
    }
}

/// The default resolver: the file's folder canonicalised, so it must exist.
fn resolve_file(path: &Path) -> std::io::Result<PathBuf> {
    let missing = || std::io::Error::from(std::io::ErrorKind::NotFound);
    let name = path.file_name().ok_or_else(missing)?;
    let folder = path.parent().ok_or_else(missing)?.canonicalize()?;
    Ok(folder.join(name))
}

const IN_A_FOLDER: &str = "a file to follow must be an absolute path in an existing folder";

fn refused(detail: &str) -> IpcError {
    IpcError::new(
        &codes::STREAM_SOURCE,
        format!("The stream source is not valid: {detail}."),
    )
}

/// The host a file path reaches over the network, if it is a network path: `\\host\…`,
/// `\\?\UNC\host\…`, or on Windows `//host/…`. Read from the text alone, so nothing is
/// contacted to find out (B06-T06 review).
pub(crate) fn network_host(path: &str) -> Option<String> {
    let separator = |c: char| c == '\\' || (cfg!(windows) && c == '/');
    let lower = path.to_ascii_lowercase();
    let rest = if lower.starts_with(r"\\?\unc\") {
        &path[8..]
    } else if lower.starts_with(r"\\?\") || lower.starts_with(r"\\.\") {
        // A verbatim or device path to a local drive.
        return None;
    } else {
        let mut chars = path.chars();
        match (chars.next(), chars.next()) {
            (Some(a), Some(b)) if separator(a) && separator(b) => &path[2..],
            _ => return None,
        }
    };
    let host = rest.split(separator).next().unwrap_or_default();
    (!host.is_empty()).then(|| host.to_owned())
}

impl Default for StreamConnector {
    fn default() -> Self {
        Self::new(sonarithm_stream::connect)
    }
}

impl std::fmt::Debug for StreamConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StreamConnector")
    }
}

/// The transport name and target of `endpoint` as the protocol shows them: a file by its
/// name alone (ADR-0017 §7), URLs without user information.
pub(crate) fn target(endpoint: &Endpoint) -> (&'static str, String, Option<String>) {
    match endpoint {
        Endpoint::WebSocket { url } => ("websocket", without_userinfo(url), None),
        Endpoint::Osc { port } => ("osc", port.to_string(), None),
        Endpoint::Serial { port, baud } => ("serial", format!("{port}@{baud}"), None),
        Endpoint::Mqtt { url, topic } => ("mqtt", without_userinfo(url), Some(topic.clone())),
        Endpoint::Tail { path } => (
            "tail",
            path.file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
            None,
        ),
        _ => ("unknown", String::new(), None),
    }
}

/// `scheme://user:password@host/path` → `scheme://host/path`.
fn without_userinfo(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(end);
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    format!("{scheme}://{host}{path}")
}

/// A URL as an open stream shows, says and saves it: without user information, query and
/// fragment. A query can hold a token (AGENTS rule 9). The consent prompt still shows it.
pub(crate) fn shown_url(url: &str) -> String {
    let url = without_userinfo(url);
    url.split(['?', '#']).next().unwrap_or_default().to_owned()
}

/// The endpoint of a stream source the user chose, from its text alone: nothing on disk or
/// the network is touched, since this runs before the consent prompt (ADR-0012). A file to
/// follow must be an absolute path with a file name; [`StreamConnector::resolve`] checks
/// its folder after the user confirms (ADR-0017 §7).
///
/// # Errors
///
/// `SNR-APP-071` for an unknown transport, a missing or bad address, or a file that is not
/// an absolute path with a name.
pub(crate) fn endpoint(
    transport: &str,
    url: Option<&str>,
    port: Option<&str>,
    topic: Option<&str>,
    path: Option<&str>,
) -> Result<Endpoint, IpcError> {
    if let Some(path) = path
        && transport == "tail"
    {
        let path = Path::new(path);
        if !path.is_absolute() || path.file_name().is_none() {
            return Err(refused(IN_A_FOLDER));
        }
    }
    Endpoint::from_parts(transport, url, port, topic, path).map_err(|err| refused(&err.to_string()))
}

/// What the user does to a stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StreamAction {
    Pause,
    Resume,
    Hide,
    /// Both at once (B06-T06 review): `paused` pauses the data and holds the notices,
    /// `hidden` logs the notices only, and both off resumes. One call, so turning one off
    /// never lifts the other for a moment.
    Set {
        paused: bool,
        hidden: bool,
    },
    Stop,
}

struct Live {
    transport: &'static str,
    target: String,
    topic: Option<String>,
    /// When its rows came.
    arrivals: Arrivals,
    connection: Connection,
    last: ConnectionState,
    /// The user was told that a followed file's columns have changed.
    columns_told: bool,
    /// The user was told that a followed file holds numbers that could be read two ways.
    numbers_told: bool,
}

/// The first of the columns `names`, and how many more there are, as message arguments.
/// `None` without a column.
pub(crate) fn columns_named(names: &[String]) -> Option<Args> {
    let (first, rest) = names.split_first()?;
    let more = u32::try_from(rest.len()).unwrap_or(u32::MAX);
    Some(
        Args::new()
            .text("field", first.clone())
            .number("more", f64::from(more)),
    )
}

/// The open streams and their notices, on the control thread.
pub(crate) struct LiveStreams {
    streams: BTreeMap<String, Live>,
    /// Names outlive their streams, for notices queued before a stop.
    names: BTreeMap<String, String>,
    limiter: RateLimiter,
    localizer: Option<Localizer>,
}

impl LiveStreams {
    pub(crate) fn new() -> Self {
        Self {
            streams: BTreeMap::new(),
            names: BTreeMap::new(),
            limiter: RateLimiter::new(),
            localizer: Localizer::new("en-US").ok(),
        }
    }

    pub(crate) fn open(&mut self, id: String, endpoint: &Endpoint, connection: Connection) {
        let (transport, mut target, topic) = target(endpoint);
        if matches!(endpoint, Endpoint::WebSocket { .. } | Endpoint::Mqtt { .. }) {
            target = shown_url(&target);
        }
        self.names.insert(id.clone(), target.clone());
        self.streams.insert(
            id,
            Live {
                transport,
                target,
                topic,
                arrivals: Arrivals::default(),
                connection,
                last: ConnectionState::Connecting,
                columns_told: false,
                numbers_told: false,
            },
        );
    }

    /// Pauses, resumes, hides or stops stream `id` (A11Y-16).
    pub(crate) fn act(&mut self, id: &str, action: StreamAction) -> Result<(), IpcError> {
        let Some(live) = self.streams.get_mut(id) else {
            return Err(IpcError::new(
                &codes::UNKNOWN_STREAM,
                format!("No open stream has the ID {id}."),
            ));
        };
        match action {
            StreamAction::Pause => {
                live.connection.pause();
                self.limiter.pause(id);
            }
            StreamAction::Resume => {
                live.connection.resume();
                self.limiter.resume(id);
            }
            StreamAction::Hide => self.limiter.hide(id),
            StreamAction::Set { paused, hidden } => {
                if paused {
                    live.connection.pause();
                } else {
                    live.connection.resume();
                }
                match (paused, hidden) {
                    (_, true) => self.limiter.hide(id),
                    (true, false) => self.limiter.pause(id),
                    (false, false) => self.limiter.resume(id),
                }
            }
            StreamAction::Stop => {
                if let Some(mut live) = self.streams.remove(id) {
                    live.connection.stop();
                }
                self.limiter.stop(id);
            }
        }
        Ok(())
    }

    /// A read handle on stream `id`'s rows (B06-T07).
    pub(crate) fn reader(&self, id: &str) -> Result<sonarithm_stream::TableReader, IpcError> {
        self.live(id).map(|live| live.connection.reader())
    }

    /// A read handle on stream `id`'s rows, and when they came ("Listen live").
    pub(crate) fn rows(
        &self,
        id: &str,
    ) -> Result<(sonarithm_stream::TableReader, Arrivals), IpcError> {
        self.live(id)
            .map(|live| (live.connection.reader(), live.arrivals.clone()))
    }

    fn live(&self, id: &str) -> Result<&Live, IpcError> {
        self.streams.get(id).ok_or_else(|| {
            IpcError::new(
                &codes::UNKNOWN_STREAM,
                format!("No open stream has the ID {id}."),
            )
        })
    }

    /// Stops every stream (shutdown).
    pub(crate) fn stop_all(&mut self) {
        for (id, mut live) in std::mem::take(&mut self.streams) {
            live.connection.stop();
            self.limiter.stop(&id);
        }
    }

    pub(crate) fn list(&self) -> Vec<StreamInfo> {
        self.streams
            .iter()
            .map(|(id, live)| {
                let status = live.connection.status();
                StreamInfo {
                    id: id.clone(),
                    transport: live.transport.to_owned(),
                    target: live.target.clone(),
                    topic: live.topic.clone(),
                    // Only the session knows its spec: the app core fills it in.
                    playable: false,
                    quiet: live.arrivals.quiet(),
                    connection: match status.state {
                        ConnectionState::Connecting => StreamConnection::Connecting,
                        ConnectionState::Connected => StreamConnection::Connected,
                        ConnectionState::Paused => StreamConnection::Paused,
                        ConnectionState::Reconnecting => StreamConnection::Reconnecting,
                        _ => StreamConnection::Stopped,
                    },
                    notices: match self.limiter.state(id) {
                        StreamState::Paused => StreamNotices::Paused,
                        StreamState::Hidden => StreamNotices::Hidden,
                        _ => StreamNotices::Active,
                    },
                    received: status.received,
                    invalid: status.invalid,
                    repaired: status.repaired,
                }
            })
            .collect()
    }

    /// The name of stream `id` as the user knows it.
    pub(crate) fn name(&self, id: &str) -> String {
        self.names.get(id).cloned().unwrap_or_else(|| id.to_owned())
    }

    /// Whether stream `id` has rows.
    pub(crate) fn has_rows(&self, id: &str) -> bool {
        self.streams.get(id).is_some_and(|live| {
            let rows = live
                .connection
                .read(sonarithm_stream::StreamTable::next_seq);
            rows.is_some_and(|rows| rows > 0)
        })
    }

    /// Whether stream `id` is connected and had data, and none has come for a while.
    pub(crate) fn ran_dry(&self, id: &str) -> bool {
        self.streams
            .get(id)
            .is_some_and(|live| live.arrivals.ran_dry())
    }

    /// Whether `alarm`, whose earcon has sounded at `now`, is spoken, or only logged while
    /// its condition stays on. This is the only way an alarm is announced, so none is said
    /// twice: the streams themselves make no alarm events.
    pub(crate) fn alarm(&mut self, alarm: &LiveAlarm, now: Seconds) -> bool {
        self.limiter.alarm(&alarm.stream, &alarm.condition, now)
    }

    /// `alarm` was to be spoken and could not be: it does not count, so the next alarm of
    /// its condition is spoken.
    pub(crate) fn alarm_unspoken(&mut self, alarm: &LiveAlarm) {
        self.limiter.unspoken(&alarm.stream, &alarm.condition);
    }

    /// One tick at `now`: connection changes become events, and the notices due become
    /// stream announcements (errors and alarms as errors, hidden ones log only).
    pub(crate) fn tick(&mut self, now: Seconds) -> Vec<Announcement> {
        for (id, live) in &mut self.streams {
            let status = live.connection.status();
            let rows = live
                .connection
                .read(sonarithm_stream::StreamTable::next_seq)
                .unwrap_or(0);
            live.arrivals.observe(now.0, rows, status.state);
            let event = match (live.last, status.state) {
                (before, after) if before == after => None,
                // Resuming is the user's own action, not news.
                (ConnectionState::Paused, ConnectionState::Connected)
                | (_, ConnectionState::Paused) => None,
                (_, ConnectionState::Connected) => Some((EventKind::Connected, String::new())),
                // Never connected: the first failure is an error, spoken whatever the state.
                (ConnectionState::Connecting, ConnectionState::Reconnecting) => Some((
                    EventKind::Error,
                    status.last_error.clone().unwrap_or_default(),
                )),
                (_, ConnectionState::Reconnecting) => Some((
                    EventKind::Disconnected,
                    status.last_error.clone().unwrap_or_default(),
                )),
                _ => None,
            };
            live.last = status.state;
            // Once for a stream, and never dropped: data the user may want is left out until
            // they connect again.
            let columns = (status.columns_changed && !live.columns_told)
                .then(|| {
                    let localizer = self.localizer.as_ref()?;
                    localizer
                        .format("stream-columns-changed", &Args::new())
                        .ok()
                })
                .flatten()
                .map(|detail| (EventKind::Error, detail));
            live.columns_told |= columns.is_some();
            // Once too: these numbers are not heard, whatever comes later (F-254).
            let numbers = (!live.numbers_told)
                .then(|| {
                    let args = columns_named(&status.unsettled_numbers)?;
                    let localizer = self.localizer.as_ref()?;
                    localizer.format("stream-unsettled-numbers", &args).ok()
                })
                .flatten()
                .map(|detail| (EventKind::Error, detail));
            live.numbers_told |= numbers.is_some();
            for (kind, detail) in event.into_iter().chain(columns).chain(numbers) {
                self.limiter
                    .push(StreamEvent::new(id.clone(), kind, now, detail));
            }
        }
        self.limiter
            .poll(now)
            .iter()
            .filter_map(|notice| self.announcement(notice))
            .collect()
    }

    /// The announcement for a notice, from the `stream-*` messages.
    fn announcement(&self, notice: &Notice) -> Option<Announcement> {
        let localizer = self.localizer.as_ref()?;
        let name = self.name(&notice.stream);
        let args = Args::new()
            .text("stream", name)
            .text("detail", notice.detail.clone());
        let text = match (notice.kind, notice.count) {
            (EventKind::Alarm, _) => localizer.format("stream-alarm", &args),
            (EventKind::Error, _) => localizer.format("stream-error", &args),
            (EventKind::Connected, 1) => localizer.format("stream-connected", &args),
            (EventKind::Disconnected, 1) => localizer.format("stream-disconnected", &args),
            (_, 1) => localizer.format("stream-event", &args),
            (kind, count) => {
                let seconds = (notice.span.1.0 - notice.span.0.0).ceil().max(1.0);
                localizer.format(
                    "stream-summary",
                    &args
                        .text("kind", kind_key(kind))
                        .number("count", f64::from(count))
                        .number("seconds", seconds),
                )
            }
        }
        .ok()?;
        let mut announcement = if notice.urgent {
            Announcement::error(text.clone(), text)
        } else {
            let mut status = Announcement::status(text.clone(), text);
            status.class = Class::Stream;
            status
        };
        announcement.speak = notice.spoken;
        Some(announcement)
    }
}

/// The `$kind` selector of `stream-summary`.
fn kind_key(kind: EventKind) -> &'static str {
    match kind {
        EventKind::Threshold => "threshold",
        EventKind::Anomaly => "anomaly",
        EventKind::Connected => "connected",
        EventKind::Disconnected => "disconnected",
        EventKind::Error => "error",
        _ => "alarm",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_lose_their_user_information() {
        assert_eq!(
            without_userinfo("ws://ann:secret@example.org:9000/feed"),
            "ws://example.org:9000/feed"
        );
        assert_eq!(
            without_userinfo("ws://localhost:9000"),
            "ws://localhost:9000"
        );
        assert_eq!(without_userinfo("not a url"), "not a url");
        // An `@` in the query belongs to it, not to a user name.
        assert_eq!(
            without_userinfo("ws://ann@example.org?to=bob@home"),
            "ws://example.org?to=bob@home"
        );
    }

    /// An open stream is shown, said and saved without its query, which can hold a token.
    #[test]
    fn listen_live_an_open_stream_is_named_without_its_query() {
        assert_eq!(
            shown_url("ws://ann:secret@example.org:9000/feed?token=abc#x"),
            "ws://example.org:9000/feed"
        );
        assert_eq!(shown_url("ws://example.org?token=a/b"), "ws://example.org");
        assert_eq!(shown_url("mqtt://localhost:1883"), "mqtt://localhost:1883");
    }

    #[test]
    fn a_file_to_follow_is_named_alone() {
        let dir = std::env::temp_dir();
        let path = dir.join("sensor.csv");
        let endpoint = endpoint("tail", None, None, None, path.to_str()).unwrap();
        assert_eq!(target(&endpoint), ("tail", "sensor.csv".to_owned(), None));
        let relative = endpoint_err("tail", Some("sensor.csv"));
        assert_eq!(relative, "SNR-APP-071");
        assert_eq!(endpoint_err("carrier pigeon", None), "SNR-APP-071");
    }

    /// B06-T06 review: an offer reads the path's text only, so a file in a folder that does
    /// not exist is offered, and refused when it is resolved after the user confirms.
    #[test]
    fn a_missing_folder_is_refused_at_connect_not_at_offer() {
        let nowhere = std::env::temp_dir()
            .join("no such folder")
            .join("sensor.csv");
        let offered = endpoint("tail", None, None, None, nowhere.to_str()).unwrap();
        let resolved = StreamConnector::default().resolve(offered);
        assert_eq!(resolved.unwrap_err().code, "SNR-APP-071");
    }

    #[test]
    fn network_paths_name_their_host_from_the_text() {
        assert_eq!(
            network_host(r"\\203.0.113.5\share\log.csv").as_deref(),
            Some("203.0.113.5")
        );
        assert_eq!(
            network_host(r"\\?\UNC\files.example\share\log.csv").as_deref(),
            Some("files.example")
        );
        assert_eq!(network_host(r"\\?\C:\data\log.csv"), None);
        assert_eq!(network_host(r"C:\data\log.csv"), None);
        assert_eq!(network_host("/var/log/sensor.csv"), None);
        assert_eq!(network_host(r"\\"), None);
        assert_eq!(
            network_host("//files.example/share/log.csv").as_deref(),
            cfg!(windows).then_some("files.example")
        );
    }

    fn endpoint_err(transport: &str, path: Option<&str>) -> String {
        match endpoint(transport, None, None, None, path) {
            Ok(_) => "ok".to_owned(),
            Err(err) => err.code,
        }
    }
}
