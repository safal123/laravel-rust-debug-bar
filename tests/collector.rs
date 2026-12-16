mod common;

use std::time::Duration;

use laravel::cache;
use laravel::testing::prelude::*;
use laravel_rust_debug_bar::{DebugbarConfig, Source, SpanKind, Store};
use tracing::dispatcher::DefaultGuard;
use tracing::{Instrument, Span, field};

fn collect() -> (Store, DefaultGuard) {
    let config = DebugbarConfig {
        enabled: Some(true),
        max_requests: 10,
        slow_query_ms: 10,
        query_sources: true,
        except: vec!["/health-check".to_owned()],
    };
    let store = Store::new(config.max_requests);
    let guard = common::record_into(&store, &config);

    (store, guard)
}

fn request(id: &str, path: &str) -> Span {
    tracing::info_span!(
        target: "laravel::request",
        "request",
        id,
        method = "GET",
        path,
        route = field::Empty,
        http.route = field::Empty,
        http.response.status_code = field::Empty,
    )
}

fn query(sql: &str, table: &str) -> Span {
    tracing::debug_span!(
        target: "laravel::db",
        "db_query",
        otel.name = format!("SELECT {table}"),
        otel.status_code = field::Empty,
        db.system.name = "postgresql",
        db.operation.name = "SELECT",
        db.collection.name = table,
        db.query.text = sql,
    )
}

#[test]
fn it_records_a_requests_route_status_and_duration() {
    let (store, _guard) = collect();

    let span = request("req-1", "/posts/7");
    span.record("http.route", "/posts/{post}");
    span.record("http.response.status_code", 200);
    drop(span);

    let profile = store.find("req-1").expect("the request was recorded");
    assert_eq!(profile.method, "GET");
    assert_eq!(profile.path, "/posts/7");
    assert_eq!(profile.route.as_deref(), Some("/posts/{post}"));
    assert_eq!(profile.status, Some(200));
    assert!(profile.started_at > 0);
}

#[test]
fn it_records_queries_and_flags_duplicates_and_slow_ones() {
    let (store, _guard) = collect();

    request("req-1", "/posts").in_scope(|| {
        query("select * from posts", "posts").in_scope(|| ());
        for _ in 0..3 {
            query("select * from users where id = ?", "users").in_scope(|| ());
        }
        query("select * from comments", "comments").in_scope(|| std::thread::sleep(Duration::from_millis(15)));
    });

    let profile = store.find("req-1").expect("the request was recorded");
    assert_eq!(profile.queries.len(), 5);
    assert_eq!(profile.queries[1].sql, "select * from users where id = ?");
    assert_eq!(profile.queries[1].table.as_deref(), Some("users"));
    assert_eq!(profile.queries[1].system.as_deref(), Some("postgresql"));
    assert!(profile.queries[4].slow);
    assert!(!profile.queries[0].slow);

    assert_eq!(profile.duplicate_queries.len(), 1);
    assert_eq!(profile.duplicate_queries[0].sql, "select * from users where id = ?");
    assert_eq!(profile.duplicate_queries[0].count, 3);

    assert_eq!(profile.summary.query_count, 5);
    assert_eq!(profile.summary.duplicate_queries, 2);
    assert_eq!(profile.summary.slow_queries, 1);
    assert!(profile.summary.query_ms >= 15.0);
}

#[test]
fn it_records_where_in_the_application_each_query_ran() {
    let (store, _guard) = collect();
    let mut lines = Vec::new();

    request("req-1", "/posts").in_scope(|| {
        for _ in 0..2 {
            #[rustfmt::skip]
            let (span, line) = (tracing::debug_span!(target: "laravel::db", "db_query", db.query.text = "select * from users where id = ?"), line!());
            lines.push(line);
            drop(span);
        }
        #[rustfmt::skip]
        let (span, line) = (tracing::debug_span!(target: "laravel::db", "db_query", db.query.text = "select * from users where id = ?"), line!());
        lines.push(line);
        drop(span);
    });

    let profile = store.find("req-1").expect("the request was recorded");
    let at = |line| {
        Some(Source {
            file: "tests/collector.rs".to_owned(),
            line,
        })
    };
    assert_eq!(profile.queries[0].source, at(lines[0]));
    assert_eq!(profile.queries[1].source, at(lines[1]));
    assert_eq!(profile.queries[2].source, at(lines[2]));
    assert_eq!(
        profile.duplicate_queries[0].sources,
        vec![at(lines[0]).unwrap(), at(lines[2]).unwrap()],
    );
}

#[test]
fn query_sources_can_be_turned_off() {
    let config = DebugbarConfig {
        enabled: Some(true),
        max_requests: 10,
        slow_query_ms: 100,
        query_sources: false,
        except: Vec::new(),
    };
    let store = Store::new(config.max_requests);
    let _guard = common::record_into(&store, &config);

    request("req-1", "/posts").in_scope(|| query("select * from posts", "posts").in_scope(|| ()));

    let profile = store.find("req-1").expect("the request was recorded");
    assert_eq!(profile.queries[0].source, None);
}

#[laravel::test(app = common::create)]
async fn it_records_real_cache_operations() {
    let (store, _guard) = collect();

    async {
        cache::put("user:1:name", "Taylor", 10.minutes()).await.unwrap();
        let _: Option<String> = cache::get("user:1:name").await.unwrap();
        let _: Option<String> = cache::get("user:2:name").await.unwrap();
    }
    .instrument(request("req-1", "/users"))
    .await;

    let profile = store.find("req-1").expect("the request was recorded");
    let operations: Vec<_> = profile
        .cache
        .iter()
        .map(|operation| (operation.operation.as_str(), operation.key.as_deref(), operation.hit))
        .collect();

    assert_eq!(
        operations,
        [
            ("cache.put", Some("user:1:name"), None),
            ("cache.get", Some("user:1:name"), Some(true)),
            ("cache.get", Some("user:2:name"), Some(false)),
        ]
    );
    assert_eq!(profile.summary.cache_hits, 1);
    assert_eq!(profile.summary.cache_misses, 1);
}

#[test]
fn it_builds_a_timeline_of_nested_spans() {
    let (store, _guard) = collect();

    request("req-1", "/checkout").in_scope(|| {
        tracing::info_span!(target: "app", "charge_card").in_scope(|| {
            let span = query("select * from cards", "cards");
            span.record("otel.status_code", "error");
            span.in_scope(|| ());
        });
    });

    let profile = store.find("req-1").expect("the request was recorded");
    let timeline: Vec<_> = profile
        .timeline
        .iter()
        .map(|span| (span.label.as_str(), span.kind, span.depth, span.failed))
        .collect();

    assert_eq!(
        timeline,
        [
            ("charge_card", SpanKind::Other, 1, false),
            ("SELECT cards", SpanKind::Query, 2, true),
        ]
    );
    assert!(profile.queries[0].failed);
    assert_eq!(profile.summary.errors, 1);
}

#[test]
fn it_lists_spans_in_the_order_they_started_even_when_they_close_out_of_order() {
    let (store, _guard) = collect();

    request("req-1", "/").in_scope(|| {
        let first = query("select * from posts", "posts");
        std::thread::sleep(Duration::from_millis(2));
        let second = query("select * from users", "users");
        drop(second);
        drop(first);
    });

    let profile = store.find("req-1").expect("the request was recorded");
    let queries: Vec<_> = profile.queries.iter().map(|query| query.sql.as_str()).collect();
    let timeline: Vec<_> = profile.timeline.iter().map(|span| span.label.as_str()).collect();

    assert_eq!(queries, ["select * from posts", "select * from users"]);
    assert_eq!(timeline, ["SELECT posts", "SELECT users"]);
}

#[test]
fn it_records_outgoing_requests_mail_and_jobs() {
    let (store, _guard) = collect();

    request("req-1", "/orders").in_scope(|| {
        tracing::info_span!(
            target: "laravel::http::client",
            "http_client",
            method = "POST",
            url = "https://api.stripe.com/v1/charges",
            otel.name = "POST",
            otel.status_code = field::Empty,
            http.response.status_code = 201,
        )
        .in_scope(|| ());
        tracing::debug_span!(
            target: "laravel::mail",
            "mail",
            otel.name = "mail.send",
            otel.status_code = field::Empty,
            mail.mailer = "log",
            mail.recipients = 2,
        )
        .in_scope(|| ());
        tracing::info_span!(
            target: "laravel::queue",
            "job",
            job = "orders.ship",
            connection = "sync",
            queue = "default",
            otel.name = "orders.ship",
            otel.status_code = field::Empty,
        )
        .in_scope(|| ());
    });

    let profile = store.find("req-1").expect("the request was recorded");
    assert_eq!(profile.http[0].method, "POST");
    assert_eq!(profile.http[0].url, "https://api.stripe.com/v1/charges");
    assert_eq!(profile.http[0].status, Some(201));
    assert_eq!(profile.mail[0].operation, "mail.send");
    assert_eq!(profile.mail[0].recipients, Some(2));
    assert_eq!(profile.jobs[0].name, "orders.ship");
    assert_eq!(profile.jobs[0].queue.as_deref(), Some("default"));
    assert_eq!(profile.summary.http_calls, 1);
    assert_eq!(profile.summary.mails, 1);
    assert_eq!(profile.summary.jobs, 1);
}

#[test]
fn it_records_the_requests_log_lines_but_not_the_frameworks_debug_chatter() {
    let (store, _guard) = collect();

    request("req-1", "/").in_scope(|| {
        tracing::info!(target: "app", user = 42, "Signed in");
        tracing::debug!(target: "app::billing", "Checked the plan");
        tracing::error!(target: "laravel::queue", "Job failed");
        tracing::debug!(target: "laravel::cache", key = "a", "Cache hit");
        tracing::info!(target: "laravel::request", "GET / 200 1ms");
    });

    let profile = store.find("req-1").expect("the request was recorded");
    let logs: Vec<_> = profile
        .logs
        .iter()
        .map(|log| (log.level.as_str(), log.target.as_str(), log.message.as_str()))
        .collect();

    assert_eq!(
        logs,
        [
            ("INFO", "app", "Signed in"),
            ("DEBUG", "app::billing", "Checked the plan"),
            ("ERROR", "laravel::queue", "Job failed"),
        ]
    );
    assert_eq!(profile.logs[0].fields["user"], "42");
    assert_eq!(profile.summary.errors, 1);
}

#[test]
fn it_skips_its_own_routes_and_excluded_paths() {
    let (store, _guard) = collect();

    for (id, path) in [
        ("own", "/_debugbar/requests"),
        ("asset", "/vendor/debugbar/debugbar.js"),
        ("excluded", "/health-check"),
    ] {
        request(id, path).in_scope(|| query("select 1", "users").in_scope(|| ()));
    }

    assert!(store.is_empty());
}

#[test]
fn it_ignores_work_outside_a_request() {
    let (store, _guard) = collect();

    tracing::info_span!(target: "laravel::console", "command", command = "migrate")
        .in_scope(|| query("select * from migrations", "migrations").in_scope(|| ()));
    query("select 1", "users").in_scope(|| ());

    assert!(store.is_empty());
}

#[test]
fn the_store_keeps_only_the_most_recent_requests() {
    let config = DebugbarConfig {
        enabled: Some(true),
        max_requests: 2,
        slow_query_ms: 100,
        query_sources: true,
        except: Vec::new(),
    };
    let store = Store::new(config.max_requests);
    let _guard = common::record_into(&store, &config);

    for id in ["first", "second", "third"] {
        drop(request(id, "/"));
    }

    let ids: Vec<_> = store.latest(10).iter().map(|profile| profile.id.clone()).collect();
    assert_eq!(ids, ["third", "second"]);
    assert!(store.find("first").is_none());
}
