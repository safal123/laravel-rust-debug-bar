use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::source::Source;

/// Everything the debugbar recorded about one HTTP request.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Profile {
    pub id: String,
    pub method: String,
    pub path: String,
    pub route: Option<String>,
    pub status: Option<u16>,
    /// When the request started, in milliseconds since the Unix epoch.
    pub started_at: u64,
    pub duration_ms: f64,
    pub summary: Summary,
    pub timeline: Vec<TimelineSpan>,
    pub queries: Vec<Query>,
    pub duplicate_queries: Vec<DuplicateQuery>,
    pub cache: Vec<CacheOperation>,
    pub redis: Vec<RedisCommand>,
    pub http: Vec<HttpCall>,
    pub mail: Vec<Mail>,
    pub jobs: Vec<Job>,
    pub logs: Vec<LogEntry>,
}

/// The totals shown on the collapsed bar.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Summary {
    pub query_count: usize,
    pub query_ms: f64,
    pub slow_queries: usize,
    pub duplicate_queries: usize,
    pub cache_hits: usize,
    pub cache_misses: usize,
    pub redis_commands: usize,
    pub http_calls: usize,
    pub mails: usize,
    pub jobs: usize,
    pub logs: usize,
    pub errors: usize,
}

/// Each `start_ms` is an offset from the start of the request.
#[derive(Debug, Clone, Serialize)]
pub struct TimelineSpan {
    pub label: String,
    pub kind: SpanKind,
    pub depth: usize,
    pub start_ms: f64,
    pub duration_ms: f64,
    pub failed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SpanKind {
    Query,
    Cache,
    Redis,
    Http,
    Mail,
    Job,
    Other,
}

#[derive(Debug, Clone, Serialize)]
pub struct Query {
    /// The statement with every literal replaced by `?`, as the framework records it.
    pub sql: String,
    pub system: Option<String>,
    pub operation: Option<String>,
    pub table: Option<String>,
    pub start_ms: f64,
    pub duration_ms: f64,
    pub slow: bool,
    pub failed: bool,
    /// Where in the application the query ran, when that can be told.
    pub source: Option<Source>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DuplicateQuery {
    pub sql: String,
    pub count: usize,
    pub total_ms: f64,
    /// Every place in the application that ran it, in the order they first did.
    pub sources: Vec<Source>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CacheOperation {
    /// The framework's operation name, such as `cache.get` or `cache.put`.
    pub operation: String,
    pub store: Option<String>,
    pub key: Option<String>,
    pub hit: Option<bool>,
    pub start_ms: f64,
    pub duration_ms: f64,
    pub failed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RedisCommand {
    pub command: String,
    pub start_ms: f64,
    pub duration_ms: f64,
    pub failed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct HttpCall {
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub start_ms: f64,
    pub duration_ms: f64,
    pub failed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Mail {
    /// `mail.render` or `mail.send`.
    pub operation: String,
    pub mailable: Option<String>,
    pub mailer: Option<String>,
    pub recipients: Option<u64>,
    pub start_ms: f64,
    pub duration_ms: f64,
    pub failed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Job {
    pub name: String,
    pub connection: Option<String>,
    pub queue: Option<String>,
    pub start_ms: f64,
    pub duration_ms: f64,
    pub failed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogEntry {
    pub level: String,
    pub target: String,
    pub message: String,
    pub fields: BTreeMap<String, String>,
    pub at_ms: f64,
}

impl Profile {
    /// Put each list in start order and fill in the summary once the request is over.
    pub(crate) fn finish(&mut self, duration_ms: f64) {
        self.duration_ms = duration_ms;
        self.sort_by_start();
        self.duplicate_queries = duplicates(&self.queries);
        self.summary = Summary {
            query_count: self.queries.len(),
            query_ms: round(self.queries.iter().map(|query| query.duration_ms).sum()),
            slow_queries: self.queries.iter().filter(|query| query.slow).count(),
            duplicate_queries: self.duplicate_queries.iter().map(|duplicate| duplicate.count - 1).sum(),
            cache_hits: self
                .cache
                .iter()
                .filter(|operation| operation.hit == Some(true))
                .count(),
            cache_misses: self
                .cache
                .iter()
                .filter(|operation| operation.hit == Some(false))
                .count(),
            redis_commands: self.redis.len(),
            http_calls: self.http.len(),
            mails: self.mail.iter().filter(|mail| mail.operation == "mail.send").count(),
            jobs: self.jobs.len(),
            logs: self.logs.len(),
            errors: self.logs.iter().filter(|log| log.level == "ERROR").count()
                + self.timeline.iter().filter(|span| span.failed).count(),
        };
    }

    // Spans are recorded as they close, and a span can outlive one that started after it...
    fn sort_by_start(&mut self) {
        self.timeline
            .sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms).then(a.depth.cmp(&b.depth)));
        self.queries.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
        self.cache.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
        self.redis.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
        self.http.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
        self.mail.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
        self.jobs.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
    }
}

fn duplicates(queries: &[Query]) -> Vec<DuplicateQuery> {
    let mut groups: HashMap<&str, (usize, DuplicateQuery)> = HashMap::new();

    for (position, query) in queries.iter().enumerate() {
        let (_, group) = groups.entry(query.sql.as_str()).or_insert_with(|| {
            let group = DuplicateQuery {
                sql: query.sql.clone(),
                count: 0,
                total_ms: 0.0,
                sources: Vec::new(),
            };
            (position, group)
        });
        group.count += 1;
        group.total_ms += query.duration_ms;
        if let Some(source) = &query.source
            && !group.sources.contains(source)
        {
            group.sources.push(source.clone());
        }
    }

    let mut duplicates: Vec<_> = groups.into_values().filter(|(_, group)| group.count > 1).collect();
    duplicates.sort_by_key(|(first, group)| (std::cmp::Reverse(group.count), *first));

    duplicates
        .into_iter()
        .map(|(_, group)| DuplicateQuery {
            total_ms: round(group.total_ms),
            ..group
        })
        .collect()
}

/// Milliseconds rounded to the microsecond.
pub(crate) fn round(ms: f64) -> f64 {
    (ms * 1000.0).round() / 1000.0
}
