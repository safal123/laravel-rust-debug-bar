use laravel::config::{Config, Section};

#[derive(Debug, Clone, Section)]
pub struct DebugbarConfig {
    /// Turn the debugbar on or off. Left unset, it follows `APP_DEBUG` in the `local` environment.
    #[env("DEBUGBAR_ENABLED")]
    pub enabled: Option<bool>,

    /// How many recent requests to keep for the request history.
    #[env("DEBUGBAR_MAX_REQUESTS", default = 100)]
    pub max_requests: usize,

    /// Queries slower than this many milliseconds are highlighted.
    #[env("DEBUGBAR_SLOW_QUERY_MS", default = 100)]
    pub slow_query_ms: u64,

    /// Record the file and line in the application that ran each query.
    #[env("DEBUGBAR_QUERY_SOURCES", default = true)]
    pub query_sources: bool,

    /// Path prefixes the debugbar ignores, in addition to its own routes and assets.
    #[env("DEBUGBAR_EXCEPT", separator = ",")]
    pub except: Vec<String>,
}

impl DebugbarConfig {
    pub fn is_enabled(config: &Config) -> bool {
        let app = &config.app;

        if app.env.is_production() {
            return false;
        }

        config
            .section::<Self>()
            .enabled
            .unwrap_or(app.debug && app.env.is_local())
    }

    pub fn is_forced_on(config: &Config) -> bool {
        config.section::<Self>().enabled == Some(true)
    }

    /// Whether the debugbar leaves requests to `path` alone.
    pub fn ignores(&self, path: &str) -> bool {
        self.ignored_paths().any(|prefix| path.starts_with(prefix))
    }

    /// The path prefixes the debugbar leaves alone: its own routes and assets, and the prefixes in
    /// `DEBUGBAR_EXCEPT`.
    pub fn ignored_paths(&self) -> impl Iterator<Item = &str> {
        OWN_PATHS
            .iter()
            .copied()
            .chain(self.except.iter().map(String::as_str))
            .filter(|prefix| !prefix.is_empty())
    }
}

const OWN_PATHS: [&str; 2] = ["/_debugbar", "/vendor/debugbar"];
