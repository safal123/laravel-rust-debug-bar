mod common;

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel::view::Html;
use laravel_rust_debug_bar::InjectDebugbar;

const PAGE: &str = "<!DOCTYPE html><html><head><title>Orders</title></head><body><h1>Orders</h1></body></html>";
const APP_PAGE: &str = r#"<!DOCTYPE html><html><head><meta charset="utf-8"><title>App</title><script type="module" src="/build/app.js"></script></head><body><div id="app"></div><script>window.ready = true;</script></body></html>"#;

fn with_pages(builder: ApplicationBuilder) -> ApplicationBuilder {
    builder.with_routing(|routing, _| {
        routing.routes(|route| {
            route.get("/orders", async || Html::raw(PAGE));
            route.get("/shouting", async || {
                Html::raw("<HTML><BODY><H1>Orders</H1></BODY></HTML>")
            });
            route.get("/quoted", async || {
                Html::raw("<html><body><script>const end = '</body>';</script><p>Done</p></body></html>")
            });
            route.get("/app", async || Html::raw(APP_PAGE));
            route.get("/fragment", async || Html::raw("<li>Order 7</li>"));
            route.get("/orders.json", async || Json(json!({ "orders": [] })));
            route.post("/orders", async || Redirect::to("/orders"));
        });
    })
}

fn create() -> Application {
    with_pages(common::enabled()).create()
}

fn excluding_orders() -> Application {
    with_pages(common::enabled().with_env("DEBUGBAR_EXCEPT", "/orders")).create()
}

fn excluding_health_checks() -> Application {
    with_pages(common::enabled().with_env("DEBUGBAR_EXCEPT", "/up,/metrics")).create()
}

fn without_the_middleware() -> Application {
    with_pages(common::enabled())
        .with_middleware(|middleware, _| {
            middleware.remove::<InjectDebugbar>();
        })
        .create()
}

fn disabled() -> Application {
    with_pages(common::configure()).create()
}

#[laravel::test(app = create)]
async fn it_adds_the_debugbar_to_the_head_of_html_pages(app: Application) {
    let response = app.get("/orders").await;
    let id = response.header("x-request-id").expect("a request ID").to_string();

    response
        .assert_ok()
        .assert_see_in_order(&[
            "<title>Orders</title>",
            "<script type=\"module\" src=\"",
            "/vendor/debugbar/debugbar.js?id=",
            &format!("data-request-id=\"{id}\""),
            "/_debugbar/requests",
            "/vendor/debugbar/debugbar.css?id=",
            "data-ignore=\"/_debugbar,/vendor/debugbar\"",
            "</script></head><body><h1>Orders</h1>",
        ])
        .assert_dont_see("<link");
}

#[laravel::test(app = create)]
async fn the_debugbar_runs_before_the_pages_own_scripts(app: Application) {
    app.get("/app").await.assert_see_in_order(&[
        "<meta charset=\"utf-8\"><title>App</title>",
        "data-debugbar",
        "<script type=\"module\" src=\"/build/app.js\">",
        "</head>",
    ]);
}

#[laravel::test(app = create)]
async fn the_page_keeps_a_correct_length(app: Application) {
    let response = app.get("/orders").await;
    let body = response.text();

    if let Some(length) = response.header("content-length") {
        assert_eq!(length.to_string(), body.len().to_string());
    }
    assert!(body.len() > PAGE.len());
}

#[laravel::test(app = create)]
async fn a_page_without_a_head_gets_it_before_the_closing_body_tag_in_any_case(app: Application) {
    app.get("/shouting")
        .await
        .assert_see_in_order(&["<H1>Orders</H1>", "data-debugbar", "</BODY>"]);
}

#[laravel::test(app = create)]
async fn it_adds_the_debugbar_before_the_last_closing_body_tag(app: Application) {
    app.get("/quoted").await.assert_see_in_order(&[
        "const end = '</body>';",
        "<p>Done</p>",
        "data-debugbar",
        "</body></html>",
    ]);
}

#[laravel::test(app = create)]
async fn inertia_visits_are_left_alone(app: Application) {
    app.get("/orders")
        .header("x-inertia", "true")
        .await
        .assert_ok()
        .assert_dont_see("data-debugbar");
}

#[laravel::test(app = create)]
async fn fragments_and_json_are_left_alone(app: Application) {
    app.get("/fragment").await.assert_ok().assert_dont_see("data-debugbar");
    app.get("/orders.json")
        .await
        .assert_ok()
        .assert_json(json!({ "orders": [] }));
}

#[laravel::test(app = excluding_orders)]
async fn excluded_paths_are_left_alone(app: Application) {
    app.get("/orders").await.assert_ok().assert_dont_see("data-debugbar");
}

#[laravel::test(app = excluding_health_checks)]
async fn the_page_learns_which_requests_to_skip(app: Application) {
    app.get("/orders")
        .await
        .assert_ok()
        .assert_see("data-ignore=\"/_debugbar,/vendor/debugbar,/up,/metrics\"");
}

#[laravel::test(app = without_the_middleware)]
async fn an_application_may_remove_the_middleware(app: Application) {
    app.get("/orders").await.assert_ok().assert_dont_see("data-debugbar");
}

#[laravel::test(app = disabled)]
async fn nothing_is_added_when_the_debugbar_is_off(app: Application) {
    app.get("/orders").await.assert_ok().assert_dont_see("data-debugbar");
    app.get("/vendor/debugbar/debugbar.js").await.assert_not_found();
}

#[laravel::test(app = create)]
async fn it_serves_its_assets(app: Application) {
    app.get("/vendor/debugbar/debugbar.js")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "javascript")
        .assert_see("data-debugbar");
    app.get("/vendor/debugbar/debugbar.css")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "text/css");
}

#[laravel::test(app = create)]
async fn it_serves_the_modules_the_script_imports(app: Application) {
    for module in ["js/app.js", "js/panel.js", "js/tabs/timeline.js"] {
        app.get(format!("/vendor/debugbar/{module}"))
            .await
            .assert_ok()
            .assert_header_contains("content-type", "javascript");
    }
}

#[laravel::test(app = create)]
async fn imported_modules_are_revalidated_rather_than_cached_for_good(app: Application) {
    app.get("/vendor/debugbar/js/app.js")
        .await
        .assert_ok()
        .assert_header("cache-control", "no-cache")
        .assert_header_present("etag");
}

#[laravel::test(app = create)]
async fn a_redirect_remembers_which_request_answered_with_it(app: Application) {
    let response = app.post("/orders").await;
    let id = response.header("x-request-id").expect("a request ID").to_string();

    response
        .assert_redirect_to("/orders")
        .assert_cookie("laravel_debugbar_redirect", &id);
}

#[laravel::test(app = create)]
async fn the_page_after_a_redirect_learns_which_requests_led_to_it(app: Application) {
    app.get("/orders")
        .cookie("laravel_debugbar_redirect", "first.second")
        .await
        .assert_ok()
        .assert_header("x-debugbar-redirected-from", "first,second")
        .assert_see("data-redirected-from=\"first,second\"")
        .assert_cookie_expired("laravel_debugbar_redirect");
}

#[laravel::test(app = create)]
async fn an_inertia_visit_after_a_redirect_learns_it_too(app: Application) {
    app.get("/orders.json")
        .header("x-inertia", "true")
        .cookie("laravel_debugbar_redirect", "first")
        .await
        .assert_ok()
        .assert_header("x-debugbar-redirected-from", "first")
        .assert_dont_see("data-debugbar");
}

#[laravel::test(app = create)]
async fn redirects_in_a_row_are_all_remembered(app: Application) {
    let response = app.post("/orders").cookie("laravel_debugbar_redirect", "first").await;
    let id = response.header("x-request-id").expect("a request ID").to_string();

    response.assert_cookie("laravel_debugbar_redirect", &format!("first.{id}"));
}

#[laravel::test(app = create)]
async fn a_tampered_redirect_cookie_is_ignored(app: Application) {
    app.get("/orders.json")
        .cookie("laravel_debugbar_redirect", "<script>.ok-1.")
        .await
        .assert_header("x-debugbar-redirected-from", "ok-1");
}

#[laravel::test(app = create)]
async fn the_debugbars_own_requests_leave_the_redirect_for_the_page(app: Application) {
    app.get("/vendor/debugbar/debugbar.js")
        .cookie("laravel_debugbar_redirect", "first")
        .await
        .assert_ok()
        .assert_header_missing("x-debugbar-redirected-from");
}
