use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use serde::Serialize;

/// The place in the application's own code that ran a query.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Source {
    /// Relative to the application's root, such as `src/http/handlers/posts.rs`.
    pub file: String,
    pub line: u32,
}

static APP_ROOT: LazyLock<Option<PathBuf>> = LazyLock::new(|| std::env::current_dir().ok());

/// The innermost frame on the current stack that is in the application's own code.
///
/// Cargo records the application's own source files relative to its root and its dependencies'
/// with absolute paths, so the first relative path on the stack is the application's. Without
/// debug info, as in a release build, there is none.
pub(crate) fn caller() -> Option<Source> {
    let mut found = None;

    backtrace::trace(|frame| {
        found = app_source(frame);
        found.is_none()
    });

    found
}

/// Resolving a frame to a file and line is the slow part, and a call site's frames are the same
/// every time it runs, so each address is resolved once.
static RESOLVED: LazyLock<Mutex<HashMap<usize, Option<Source>>>> = LazyLock::new(Mutex::default);

fn app_source(frame: &backtrace::Frame) -> Option<Source> {
    let address = frame.ip() as usize;
    if let Some(source) = RESOLVED.lock().ok()?.get(&address) {
        return source.clone();
    }

    let mut found = None;
    backtrace::resolve_frame(frame, |symbol| {
        if found.is_none()
            && let (Some(file), Some(line)) = (symbol.filename(), symbol.lineno())
        {
            found = app_file(file).map(|file| Source { file, line });
        }
    });

    RESOLVED.lock().ok()?.insert(address, found.clone());
    found
}

fn app_file(file: &Path) -> Option<String> {
    let relative = if file.is_relative() {
        file.strip_prefix(".").unwrap_or(file)
    } else {
        file.strip_prefix(APP_ROOT.as_deref()?).ok()?
    };

    let in_own_code = !relative
        .components()
        .any(|part| matches!(part.as_os_str().to_str(), Some("target" | ".cargo" | "vendor")));
    let is_the_debugbar = APP_ROOT.as_deref().is_some_and(|root| {
        root.join(relative)
            .starts_with(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))
    });

    (in_own_code && !is_the_debugbar).then(|| relative.to_string_lossy().into_owned())
}
