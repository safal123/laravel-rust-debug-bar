mod common;

use laravel::cache;
use laravel::testing::prelude::*;
use laravel_rust_debug_bar::{DebugbarConfig, Store};
use tracing::dispatcher::DefaultGuard;

fn create() -> Application {
    common::enabled()
        .with_routing(|routing, _| {
            routing.routes(|route| {
                route.get("/orders/{order}", async || -> laravel::Result<&'static str> {
                    cache::put("orders:7", "shipped", 10.minutes()).await?;
                    let _: Option<String> = cache::get("orders:7").await?;
                    tracing::info!(target: "app", order = 7, "Showed the order");

                    Ok("Order 7")
                });
            });
        })
        .create()
}

async fn record(app: &Application) -> (Store, DefaultGuard) {
    let store = (*app.resolve::<Store>().await).clone();
    let guard = common::record_into(&store, &laravel::config().section::<DebugbarConfig>().clone());

    (store, guard)
}

async fn visit(app: &Application, path: &str) -> String {
    let response = app.get(path).await;
    response.assert_ok();

    response
        .header("x-request-id")
        .expect("every response has a request ID")
        .to_string()
}

#[laravel::test(app = create)]
async fn it_lists_recorded_requests_newest_first(app: Application) {
    let (_store, _guard) = record(&app).await;
    let first = visit(&app, "/orders/7").await;
    let second = visit(&app, "/orders/8").await;

    app.get("/_debugbar/requests")
        .await
        .assert_ok()
        .assert_header_contains("cache-control", "no-store")
        .assert_json_count(2)
        .assert_json_path("0.id", second.as_str())
        .assert_json_path("1.id", first.as_str())
        .assert_json_path("1.method", "GET")
        .assert_json_path("1.path", "/orders/7")
        .assert_json_path("1.route", "/orders/{order}")
        .assert_json_path("1.status", 200)
        .assert_json_path("1.summary.cache_hits", 1)
        .assert_json_path("1.summary.logs", 1);
}

#[laravel::test(app = create)]
async fn the_list_leaves_out_each_requests_details(app: Application) {
    let (_store, _guard) = record(&app).await;
    visit(&app, "/orders/7").await;

    app.get("/_debugbar/requests")
        .await
        .assert_json_missing_path("0.queries")
        .assert_json_missing_path("0.cache")
        .assert_json_missing_path("0.timeline");
}

#[laravel::test(app = create)]
async fn it_shows_everything_recorded_about_a_request(app: Application) {
    let (_store, _guard) = record(&app).await;
    let id = visit(&app, "/orders/7").await;

    app.get(format!("/_debugbar/requests/{id}"))
        .await
        .assert_ok()
        .assert_header_contains("cache-control", "no-store")
        .assert_json(json!({
            "id": id,
            "path": "/orders/7",
            "route": "/orders/{order}",
            "status": 200,
            "cache": [
                { "operation": "cache.put", "key": "orders:7" },
                { "operation": "cache.get", "key": "orders:7", "hit": true },
            ],
            "logs": [
                { "level": "INFO", "target": "app", "message": "Showed the order", "fields": { "order": "7" } },
            ],
        }));
}

#[laravel::test(app = create)]
async fn an_unknown_request_is_not_found(app: Application) {
    app.get("/_debugbar/requests/missing")
        .header("accept", "application/json")
        .await
        .assert_not_found();
}

#[laravel::test(app = create)]
async fn the_debugbars_own_requests_are_not_recorded(app: Application) {
    let (store, _guard) = record(&app).await;
    let id = visit(&app, "/orders/7").await;

    app.get("/_debugbar/requests").await.assert_ok();
    app.get(format!("/_debugbar/requests/{id}")).await.assert_ok();

    assert_eq!(store.len(), 1);
}

#[laravel::test(app = common::create)]
async fn the_routes_do_not_exist_when_the_debugbar_is_off(app: Application) {
    app.get("/_debugbar/requests").await.assert_not_found();
}
