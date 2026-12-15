//! A debugbar for Laravel for Rust applications.
//!
//! Register [`DebugbarServiceProvider`] in `src/app.rs` to see each request's queries, cache
//! operations, logs, and timeline while developing locally.

mod config;

use laravel::config::{Config, Env};
use laravel::container::Container;
use laravel::foundation::ServiceProvider;

pub use config::DebugbarConfig;

pub struct DebugbarServiceProvider;

impl ServiceProvider for DebugbarServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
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
