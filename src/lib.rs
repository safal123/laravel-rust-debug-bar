//! A debugbar for Laravel for Rust applications.
//!
//! Register [`DebugbarServiceProvider`] in `src/app.rs` to see each request's queries, cache
//! operations, logs, and timeline while developing locally.

mod collector;
mod config;
mod middleware;
mod profile;
pub mod requests;
mod source;
mod store;

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

pub use collector::Collector;
pub use config::DebugbarConfig;
pub use middleware::InjectDebugbar;
pub use profile::{
    CacheOperation, DuplicateQuery, HttpCall, Job, LogEntry, Mail, Profile, Query, RedisCommand, SpanKind, Summary,
    TimelineSpan,
};
pub use source::Source;
pub use store::Store;

pub struct DebugbarServiceProvider;

impl ServiceProvider for DebugbarServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        if !DebugbarConfig::is_enabled(app.config()) {
            return;
        }

        let config = app.config().section::<DebugbarConfig>().clone();
        let store = Store::new(config.max_requests);

        app.instance(store.clone());
        app.logging().layer(Collector::new(store, &config).into_layer());
        app.routing()
            .routes(|route| {
                route.get("/_debugbar/requests", requests::index);
                route.get("/_debugbar/requests/{id}", requests::show);
            })
            .assets("debugbar", laravel::embed!("public"));
        app.middleware().prepend(InjectDebugbar::new(&config));
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        let config = app.config();

        if config.app.env.is_production() && DebugbarConfig::is_forced_on(config) {
            return Err(laravel::Error::msg(
                "DEBUGBAR_ENABLED is true in production. The debugbar exposes queries and request data, so it only runs outside production.",
            ));
        }

        Ok(())
    }
}
