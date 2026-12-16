# Changelog

All notable changes to `laravel-rust-debug-bar` are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate uses [Semantic Versioning](https://semver.org/).

## [0.1.4] - 2026-12-16

### Changed

- The bar's script now loads before the page's own scripts, so it sees the page's first requests, such as the one for Inertia's deferred props.
- The bar has an off-white background, so it stands apart from a white page.

## [0.1.3] - 2026-12-16

### Added

- Each query shows the file and line in your application that ran it. Repeated queries list every place that ran them.
- Repeated queries get a light highlight in the list, and a **Repeated only** filter narrows the list to them.
- `DEBUGBAR_QUERY_SOURCES` turns off the file-and-line lookup.

## [0.1.2] - 2026-12-16

### Fixed

- The bar now follows pages that Inertia shows without sending a request: prefetched pages, and pages reached with the back button.

## [0.1.1] - 2026-12-16

### Fixed

- Apps on laravel-rust 0.2 no longer fail to build with "`DebugbarServiceProvider` does not implement `ServiceProvider`". The crate now accepts laravel-rust 0.2 as well as 0.3.

## [0.1.0] - 2026-12-16

### Added

- The first release: a bar at the bottom of every page during local development. It shows the request, a timeline, database queries (with repeated-query detection), cache, Redis, outgoing HTTP, mail, jobs, and logs.
- It follows Inertia visits and AJAX requests, and lists form submissions as redirects before the page they led to.
- It has System, Light, and Dark themes.
- It stays off outside local debug mode, and refuses to start when forced on in production.

[0.1.4]: https://crates.io/crates/laravel-rust-debug-bar/0.1.4
[0.1.3]: https://crates.io/crates/laravel-rust-debug-bar/0.1.3
[0.1.2]: https://crates.io/crates/laravel-rust-debug-bar/0.1.2
[0.1.1]: https://crates.io/crates/laravel-rust-debug-bar/0.1.1
[0.1.0]: https://crates.io/crates/laravel-rust-debug-bar/0.1.0
