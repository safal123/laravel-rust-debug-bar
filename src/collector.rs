use std::collections::BTreeMap;
use std::fmt;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::Context;
use tracing_subscriber::registry::{LookupSpan, SpanRef};

use crate::DebugbarConfig;
use crate::profile::{
    CacheOperation, HttpCall, Job, LogEntry, Mail, Profile, Query, RedisCommand, SpanKind, TimelineSpan, round,
};
use crate::source::{self, Source};
use crate::store::Store;

const REQUEST_TARGET: &str = "laravel::request";
const UNTRACED_TARGET: &str = "laravel::untraced";

/// A `tracing` layer that turns the framework's spans and log events into one [`Profile`] per
/// request, and keeps finished profiles in a [`Store`].
pub struct Collector {
    store: Store,
    config: DebugbarConfig,
}

impl Collector {
    pub fn new(store: Store, config: &DebugbarConfig) -> Self {
        if config.query_sources {
            // The first lookup loads the binary's debug info, which takes a while; do it now,
            // rather than during the first request.
            std::thread::spawn(source::caller);
        }

        Self {
            store,
            config: config.clone(),
        }
    }

    /// The collector, filtered to the framework's `debug` spans, the application's own `debug`
    /// logs, and everything else at `info` and above.
    pub fn into_layer<S>(self) -> impl Layer<S>
    where
        S: Subscriber + for<'a> LookupSpan<'a>,
    {
        let targets = Targets::new()
            .with_target("laravel", Level::DEBUG)
            .with_target("app", Level::DEBUG)
            .with_default(Level::INFO);

        self.with_filter(targets)
    }
}

/// The profile of a request in progress, kept on the request's span.
struct Recording {
    profile: Profile,
    started: Instant,
}

struct Started(Instant);

/// Where in the application a query span was opened.
struct Caller(Option<Source>);

impl<S> Layer<S> for Collector
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(id) else { return };
        let mut fields = Fields::default();
        attrs.record(&mut fields);

        if span.metadata().target() == REQUEST_TARGET {
            if let Some(recording) = self.start_recording(&fields) {
                span.extensions_mut().insert(recording);
            }
        } else if !is_recorded(&span) {
            return;
        }

        let caller = (self.config.query_sources && is_query(span.metadata())).then(source::caller);

        let mut extensions = span.extensions_mut();
        if let Some(caller) = caller {
            extensions.insert(Caller(caller));
        }
        extensions.insert(Started(Instant::now()));
        extensions.insert(fields);
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(id) else { return };

        if let Some(fields) = span.extensions_mut().get_mut::<Fields>() {
            values.record(fields);
        }
    }

    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        let metadata = event.metadata();
        if !is_log_worth_showing(metadata) {
            return;
        }
        let Some(request) = ctx.event_scope(event).and_then(|scope| scope.from_root().next()) else {
            return;
        };

        let mut fields = Fields::default();
        event.record(&mut fields);

        let mut extensions = request.extensions_mut();
        let Some(recording) = extensions.get_mut::<Recording>() else {
            return;
        };
        let message = fields.take("message").unwrap_or_default();

        recording.profile.logs.push(LogEntry {
            level: metadata.level().to_string(),
            target: metadata.target().to_owned(),
            message,
            fields: fields
                .0
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect(),
            at_ms: elapsed_ms(recording.started, Instant::now()),
        });
    }

    fn on_close(&self, id: Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(&id) else { return };

        if span.metadata().target() == REQUEST_TARGET {
            self.finish_recording(&span);
            return;
        }

        let ended = Instant::now();
        let (started, fields, caller) = {
            let mut extensions = span.extensions_mut();
            let Some(Started(started)) = extensions.remove::<Started>() else {
                return;
            };
            let caller = extensions.remove::<Caller>().and_then(|Caller(source)| source);
            (started, extensions.remove::<Fields>().unwrap_or_default(), caller)
        };
        let Some(request) = span.scope().from_root().next() else {
            return;
        };
        let depth = span.scope().count().saturating_sub(1);

        let mut extensions = request.extensions_mut();
        let Some(recording) = extensions.get_mut::<Recording>() else {
            return;
        };
        let timing = Timing {
            start_ms: elapsed_ms(recording.started, started),
            duration_ms: elapsed_ms(started, ended),
            caller,
        };

        self.record_span(&mut recording.profile, span.metadata(), fields, timing, depth);
    }
}

/// When a span ran, and for a query, where in the application.
struct Timing {
    start_ms: f64,
    duration_ms: f64,
    caller: Option<Source>,
}

impl Collector {
    fn start_recording(&self, fields: &Fields) -> Option<Recording> {
        let path = fields.get("path").unwrap_or_default();
        if self.config.ignores(path) {
            return None;
        }

        let started_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_millis() as u64);

        Some(Recording {
            profile: Profile {
                id: fields.get("id").unwrap_or_default().to_owned(),
                method: fields.get("method").unwrap_or_default().to_owned(),
                path: path.to_owned(),
                started_at,
                ..Profile::default()
            },
            started: Instant::now(),
        })
    }

    fn finish_recording<S>(&self, span: &SpanRef<'_, S>)
    where
        S: for<'a> LookupSpan<'a>,
    {
        let mut extensions = span.extensions_mut();
        let Some(Recording { mut profile, started }) = extensions.remove::<Recording>() else {
            return;
        };
        let fields = extensions.remove::<Fields>().unwrap_or_default();
        drop(extensions);

        profile.route = fields
            .get("http.route")
            .or_else(|| fields.get("route"))
            .map(str::to_owned);
        profile.status = fields
            .get("http.response.status_code")
            .and_then(|status| status.parse().ok());
        profile.finish(elapsed_ms(started, Instant::now()));

        self.store.push(profile);
    }

    fn record_span(
        &self,
        profile: &mut Profile,
        metadata: &Metadata<'_>,
        mut fields: Fields,
        timing: Timing,
        depth: usize,
    ) {
        if metadata.target() == UNTRACED_TARGET {
            return;
        }

        let Timing {
            start_ms,
            duration_ms,
            caller,
        } = timing;
        let failed = fields.get("otel.status_code") == Some("error");
        let label = fields.get("otel.name").unwrap_or(metadata.name()).to_owned();

        let kind = match (metadata.target(), metadata.name()) {
            ("laravel::db", "db_query") => {
                profile.queries.push(Query {
                    sql: fields.take("db.query.text").unwrap_or_else(|| label.clone()),
                    system: fields.take("db.system.name"),
                    operation: fields.take("db.operation.name"),
                    table: fields.take("db.collection.name"),
                    start_ms,
                    duration_ms,
                    slow: duration_ms >= self.config.slow_query_ms as f64,
                    failed,
                    source: caller,
                });
                SpanKind::Query
            }
            ("laravel::cache", "cache") => {
                profile.cache.push(CacheOperation {
                    operation: label.clone(),
                    store: fields.take("cache.store"),
                    key: fields.take("cache.key"),
                    hit: fields.get("cache.hit").and_then(|hit| hit.parse().ok()),
                    start_ms,
                    duration_ms,
                    failed,
                });
                SpanKind::Cache
            }
            ("laravel::redis", "redis") => {
                profile.redis.push(RedisCommand {
                    command: label.clone(),
                    start_ms,
                    duration_ms,
                    failed,
                });
                SpanKind::Redis
            }
            ("laravel::http::client", "http_client") => {
                profile.http.push(HttpCall {
                    method: fields.take("method").unwrap_or_default(),
                    url: fields.take("url").unwrap_or_default(),
                    status: fields
                        .get("http.response.status_code")
                        .and_then(|status| status.parse().ok()),
                    start_ms,
                    duration_ms,
                    failed,
                });
                SpanKind::Http
            }
            ("laravel::mail", "mail") => {
                profile.mail.push(Mail {
                    operation: label.clone(),
                    mailable: fields.take("mail.mailable"),
                    mailer: fields.take("mail.mailer"),
                    recipients: fields.get("mail.recipients").and_then(|count| count.parse().ok()),
                    start_ms,
                    duration_ms,
                    failed,
                });
                SpanKind::Mail
            }
            ("laravel::queue", "job") => {
                profile.jobs.push(Job {
                    name: fields.take("job").unwrap_or_else(|| label.clone()),
                    connection: fields.take("connection"),
                    queue: fields.take("queue"),
                    start_ms,
                    duration_ms,
                    failed,
                });
                SpanKind::Job
            }
            _ => SpanKind::Other,
        };

        profile.timeline.push(TimelineSpan {
            label,
            kind,
            depth,
            start_ms,
            duration_ms,
            failed,
        });
    }
}

fn is_recorded<S>(span: &SpanRef<'_, S>) -> bool
where
    S: for<'a> LookupSpan<'a>,
{
    span.scope()
        .from_root()
        .next()
        .is_some_and(|root| root.extensions().get::<Recording>().is_some())
}

// The framework's own debug lines (cache hits, Redis commands) repeat what its spans already show...
fn is_log_worth_showing(metadata: &Metadata<'_>) -> bool {
    let target = metadata.target();

    if target == REQUEST_TARGET {
        return false;
    }

    !(target.starts_with("laravel") && *metadata.level() > Level::INFO)
}

fn elapsed_ms(from: Instant, to: Instant) -> f64 {
    round(to.saturating_duration_since(from).as_secs_f64() * 1000.0)
}

/// A span's or event's fields as text, keyed by field name.
#[derive(Default)]
struct Fields(BTreeMap<&'static str, String>);

impl Fields {
    fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    fn take(&mut self, name: &str) -> Option<String> {
        self.0.remove(name)
    }
}

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.0.insert(field.name(), format!("{value:?}"));
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.0.insert(field.name(), value.to_owned());
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.0.insert(field.name(), value.to_string());
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.0.insert(field.name(), value.to_string());
    }

    fn record_f64(&mut self, field: &Field, value: f64) {
        self.0.insert(field.name(), value.to_string());
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.0.insert(field.name(), value.to_string());
    }
}

fn is_query(metadata: &Metadata<'_>) -> bool {
    metadata.target() == "laravel::db" && metadata.name() == "db_query"
}
