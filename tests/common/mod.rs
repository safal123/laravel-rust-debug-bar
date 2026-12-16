#![allow(dead_code, reason = "each test file uses a different part of these helpers")]

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel_rust_debug_bar::{Collector, DebugbarConfig, DebugbarServiceProvider, Store};
use tracing::dispatcher::DefaultGuard;
use tracing_subscriber::Registry;
use tracing_subscriber::layer::SubscriberExt;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(DebugbarServiceProvider);
        })
}

pub fn create() -> Application {
    configure().create()
}

pub fn enabled() -> ApplicationBuilder {
    configure().with_env("DEBUGBAR_ENABLED", "true")
}

/// Send this thread's spans to a collector that fills `store`.
///
/// Laravel installs logging layers only when a console command such as `serve` starts, so tests
/// install the collector themselves. `#[laravel::test]` runs on one thread, so this covers the
/// whole test, including requests sent with `app.get(..)`.
pub fn record_into(store: &Store, config: &DebugbarConfig) -> DefaultGuard {
    let subscriber = Registry::default().with(Collector::new(store.clone(), config).into_layer());

    tracing::subscriber::set_default(subscriber)
}
