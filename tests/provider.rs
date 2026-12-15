use laravel::config::app::Environment;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel_debugbar::{DebugbarConfig, DebugbarServiceProvider};

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(DebugbarServiceProvider);
        })
}

fn in_environment(environment: Environment, debug: bool) -> ApplicationBuilder {
    configure().with_config(move |config, _| {
        config.app.env = environment.clone();
        config.app.debug = debug;
    })
}

fn create() -> Application {
    configure().create()
}

fn local_debug() -> Application {
    in_environment(Environment::Local, true).create()
}

fn local_without_debug() -> Application {
    in_environment(Environment::Local, false).create()
}

fn forced_on() -> Application {
    configure().with_env("DEBUGBAR_ENABLED", "true").create()
}

fn production_debug() -> Application {
    in_environment(Environment::Production, true).create()
}

fn customized() -> Application {
    configure()
        .with_envs([
            ("DEBUGBAR_MAX_REQUESTS", "25"),
            ("DEBUGBAR_SLOW_QUERY_MS", "250"),
            ("DEBUGBAR_EXCEPT", "/telescope,/horizon"),
        ])
        .create()
}

#[laravel::test(app = local_debug)]
async fn it_is_on_by_default_in_local_debug_mode() {
    assert!(DebugbarConfig::is_enabled(&laravel::config()));
}

#[laravel::test(app = local_without_debug)]
async fn it_is_off_by_default_without_debug_mode() {
    assert!(!DebugbarConfig::is_enabled(&laravel::config()));
}

#[laravel::test(app = create)]
async fn it_is_off_by_default_in_tests() {
    assert!(!DebugbarConfig::is_enabled(&laravel::config()));
}

#[laravel::test(app = forced_on)]
async fn it_can_be_turned_on_outside_local() {
    assert!(DebugbarConfig::is_enabled(&laravel::config()));
}

#[laravel::test(app = production_debug)]
async fn it_is_never_on_in_production() {
    assert!(!DebugbarConfig::is_enabled(&laravel::config()));
}

#[laravel::test]
async fn forcing_it_on_in_production_stops_the_application_from_booting() {
    let error = in_environment(Environment::Production, false)
        .with_env("DEBUGBAR_ENABLED", "true")
        .create()
        .boot()
        .await
        .expect_err("booting should fail")
        .to_string();

    assert!(error.contains("DEBUGBAR_ENABLED is true in production"), "{error}");
}

#[laravel::test(app = customized)]
async fn it_reads_its_settings_from_the_environment() {
    let config = laravel::config();
    let config = config.section::<DebugbarConfig>();

    assert_eq!(config.max_requests, 25);
    assert_eq!(config.slow_query_ms, 250);
    assert_eq!(config.except, ["/telescope", "/horizon"]);
}
