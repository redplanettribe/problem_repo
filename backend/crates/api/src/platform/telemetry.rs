//! Logs and the request id (observability decision #29).
//!
//! Node accepts or generates the request id at the edge and forwards it as `x-request-id`; the
//! API honours it, generates one when it is missing, echoes it in the response and records it on
//! the request's span. In JSON every line is one flat object with the same top-level keys as the
//! frontend's pino lines: `timestamp`, `level`, `service`, `message` and, inside a request,
//! `request_id`, followed by the event's and its spans' own fields.

use std::fmt;
use std::io;
use std::net::SocketAddr;
use std::str::FromStr;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{HeaderName, Request, Response};
use serde::ser::{SerializeMap, Serializer as _};
use serde_json::{Map, Value};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::TraceLayer;
use tracing::field::{self, Field, Visit};
use tracing::{Event, Span, Subscriber};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::format::{JsonFields, Writer};
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormattedFields, MakeWriter};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::{SubscriberInitExt as _, TryInitError};

use crate::http::client_ip::{FORWARDED_FOR_HEADER, TrustedProxies};

/// The header that carries the request id between the browser, Node and Rust.
pub const REQUEST_ID_HEADER: HeaderName = HeaderName::from_static("x-request-id");

/// The `target` of this module's spans and events, kept from before it moved into `platform` so
/// log lines and `RUST_LOG` directives naming `api::telemetry` keep matching.
const TARGET: &str = "api::telemetry";

/// The `service` key on every line, telling Rust's lines from Node's (`frontend`).
const SERVICE: &str = "backend";

/// How log lines are written, from `LOG_FORMAT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    /// One flat JSON object per line, for Sevalla's log viewer. The default.
    Json,
    /// Human-readable lines for local development.
    Pretty,
}

#[derive(Debug, thiserror::Error)]
#[error("LOG_FORMAT must be `json` or `pretty`, not `{0}`")]
pub struct InvalidLogFormat(String);

impl FromStr for LogFormat {
    type Err = InvalidLogFormat;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "json" => Ok(Self::Json),
            "pretty" => Ok(Self::Pretty),
            other => Err(InvalidLogFormat(other.to_owned())),
        }
    }
}

impl LogFormat {
    /// `LOG_FORMAT`, defaulting to JSON as in production when it is unset or empty.
    pub fn from_env() -> Result<Self, InvalidLogFormat> {
        match std::env::var("LOG_FORMAT") {
            Ok(value) if !value.is_empty() => value.parse(),
            _ => Ok(Self::Json),
        }
    }
}

/// A subscriber writing `format` lines to `writer`, filtered by `RUST_LOG`-style `directives`.
pub fn subscriber<W>(
    format: LogFormat,
    directives: &str,
    writer: W,
) -> Box<dyn Subscriber + Send + Sync>
where
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    let builder = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::builder().parse_lossy(directives))
        .with_writer(writer);
    match format {
        LogFormat::Json => Box::new(
            builder
                .fmt_fields(JsonFields::new())
                .event_format(FlatJson)
                .finish(),
        ),
        LogFormat::Pretty => Box::new(builder.finish()),
    }
}

/// Installs the process-wide subscriber: `format` lines on stdout, filtered by `RUST_LOG`
/// (`info` when unset).
pub fn init_logging(format: LogFormat) -> Result<(), TryInitError> {
    let directives = std::env::var("RUST_LOG").unwrap_or_else(|_| "info".to_owned());
    subscriber(format, &directives, io::stdout).try_init()
}

/// Accepts or generates the request id, echoes it in the response and logs each request on a
/// span that carries it, so every line logged while handling the request has its `request_id`.
/// The span also names the client's address, read through `trusted_proxies`.
pub(crate) fn with_request_id(router: Router, trusted_proxies: TrustedProxies) -> Router {
    // The last layer added is the outermost: the id is set before the span is created.
    router
        .layer(PropagateRequestIdLayer::new(REQUEST_ID_HEADER))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(move |request: &Request<Body>| {
                    request_span(request, &trusted_proxies)
                })
                .on_response(log_response::<Body>),
        )
        .layer(SetRequestIdLayer::new(REQUEST_ID_HEADER, MakeRequestUuid))
}

/// The span of one request. Health probes arrive every few seconds from compose and Sevalla, so
/// their spans are `debug` and they leave no line at the default `info`.
fn request_span<B>(request: &Request<B>, trusted_proxies: &TrustedProxies) -> Span {
    let headers = request.headers();
    let request_id = headers
        .get(&REQUEST_ID_HEADER)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    // The peer is known when the server is run with connect info, as `backend serve` is.
    let client_ip =
        request
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(peer)| {
                let forwarded_for = headers
                    .get_all(FORWARDED_FOR_HEADER)
                    .iter()
                    .filter_map(|value| value.to_str().ok());
                trusted_proxies.client_ip(peer.ip(), forwarded_for)
            });
    let method = request.method();
    let uri = request.uri();
    let span = if uri.path().starts_with("/api/health/") {
        tracing::debug_span!(
            target: TARGET,
            "request",
            %method,
            %uri,
            request_id,
            client_ip = field::Empty
        )
    } else {
        tracing::info_span!(
            target: TARGET,
            "request",
            %method,
            %uri,
            request_id,
            client_ip = field::Empty
        )
    };
    if let Some(client_ip) = client_ip {
        span.record("client_ip", field::display(client_ip));
    }
    span
}

/// One line per answered request, unless its span is filtered out.
fn log_response<B>(response: &Response<B>, latency: Duration, span: &Span) {
    if span.is_disabled() {
        return;
    }
    let duration_ms = u64::try_from(latency.as_millis()).unwrap_or(u64::MAX);
    tracing::info!(
        target: TARGET,
        status = response.status().as_u16(),
        duration_ms,
        "request finished"
    );
}

/// Writes each event as one flat JSON object. tracing-subscriber's own JSON format with
/// `flatten_event(true)` flattens only the event's fields and nests span fields under `span`,
/// which would bury `request_id`; this lifts the span fields to the top level too.
struct FlatJson;

impl<S> FormatEvent<S, JsonFields> for FlatJson
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, JsonFields>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let mut fields = Map::new();
        // From the root span inwards, then the event, so the innermost value of a name wins.
        for span in ctx
            .event_scope()
            .into_iter()
            .flat_map(|scope| scope.from_root())
        {
            if let Some(formatted) = span.extensions().get::<FormattedFields<JsonFields>>()
                && let Ok(Value::Object(span_fields)) = serde_json::from_str(formatted)
            {
                fields.extend(span_fields);
            }
        }
        event.record(&mut JsonVisitor(&mut fields));

        let metadata = event.metadata();
        let timestamp = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .map_err(fmt_error)?;
        let message = fields.remove("message").unwrap_or_default();

        let mut line = Vec::new();
        let mut serializer = serde_json::Serializer::new(&mut line);
        let mut object = serializer.serialize_map(None).map_err(fmt_error)?;
        let fixed: [(&str, Value); 5] = [
            ("timestamp", timestamp.into()),
            (
                "level",
                metadata.level().as_str().to_ascii_lowercase().into(),
            ),
            ("service", SERVICE.into()),
            ("message", message),
            ("target", metadata.target().into()),
        ];
        for (key, value) in &fixed {
            object.serialize_entry(key, value).map_err(fmt_error)?;
        }
        // A field named like one of the fixed keys is dropped.
        for (key, value) in &fields {
            if !fixed.iter().any(|(fixed_key, _)| fixed_key == key) {
                object.serialize_entry(key, value).map_err(fmt_error)?;
            }
        }
        SerializeMap::end(object).map_err(fmt_error)?;

        writer.write_str(std::str::from_utf8(&line).map_err(fmt_error)?)?;
        writeln!(writer)
    }
}

/// The formatter can only report that it failed, not why.
fn fmt_error<E>(_: E) -> fmt::Error {
    fmt::Error
}

/// Records an event's fields as JSON values.
struct JsonVisitor<'a>(&'a mut Map<String, Value>);

impl Visit for JsonVisitor<'_> {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.0.insert(field.name().to_owned(), value.into());
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.0.insert(field.name().to_owned(), value.into());
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.0.insert(field.name().to_owned(), value.into());
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.0.insert(field.name().to_owned(), value.into());
    }

    fn record_f64(&mut self, field: &Field, value: f64) {
        self.0.insert(field.name().to_owned(), value.into());
    }

    fn record_error(&mut self, field: &Field, value: &(dyn std::error::Error + 'static)) {
        self.0
            .insert(field.name().to_owned(), value.to_string().into());
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.0
            .insert(field.name().to_owned(), format!("{value:?}").into());
    }
}
