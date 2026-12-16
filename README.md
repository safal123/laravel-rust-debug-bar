# Laravel Debugbar for Rust

[![CI](https://github.com/safal123/laravel-rust-debug-bar/actions/workflows/ci.yml/badge.svg)](https://github.com/safal123/laravel-rust-debug-bar/actions/workflows/ci.yml)

A debugbar for [Laravel for Rust](https://laravel.com/rust) applications. While you develop locally, it adds a bar to the bottom of every page that shows what the request did: its database queries, cache and Redis operations, outgoing HTTP calls, mail, jobs, logs, and a timeline of all of it. It follows Inertia visits and AJAX requests too, without reloading the page.

It reads the tracing spans Laravel for Rust already emits, so your application needs no changes beyond installing the package.

- [Installation](#installation)
- [When it is on](#when-it-is-on)
- [Configuration](#configuration)
- [Using the debugbar](#using-the-debugbar)
- [How it works](#how-it-works)
- [Security](#security)
- [Limitations](#limitations)
- [Developing the package](#developing-the-package)

## Installation

Add the crate to your application:

```shell
cargo add laravel-rust-debug-bar
```

Then register its service provider in `src/app.rs`:

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_rust_debug_bar::DebugbarServiceProvider);
    })
```

That's all. Start your application with `laravel serve` (or `cargo run -- serve`) and open any page: the bar appears at the bottom.

**Requirements:** `laravel-rust` 0.2 or 0.3, Rust 1.99, and a current browser (Chrome or Edge 123+, Safari 17.5+, Firefox 120+).

## When it is on

**You don't have to do anything.** The debugbar turns itself on while you develop and stays off everywhere else, so it's safe to deploy with the package installed.

It decides from two settings your `.env` already has:

```dotenv
APP_ENV=local
APP_DEBUG=true
```

- **On** when `APP_ENV` is `local` and `APP_DEBUG` is `true`: your machine, as a new application is set up.
- **Off** everywhere else, such as on staging or production, or locally with `APP_DEBUG=false`.

To decide yourself, set `DEBUGBAR_ENABLED` in `.env`:

```dotenv
DEBUGBAR_ENABLED=false   # never show it, even locally
DEBUGBAR_ENABLED=true    # show it on a non-production server, such as a private staging box
```

It can never run in production. With `APP_ENV=production` it is always off, and setting `DEBUGBAR_ENABLED=true` there stops the application from starting, so the mistake can't go unnoticed.

When the debugbar is off, it adds nothing to your application: no routes, no middleware, and no overhead.

## Configuration

Every setting has an environment variable:

| Variable | Default | |
| --- | --- | --- |
| `DEBUGBAR_ENABLED` | not set | Turn the debugbar on or off. Not set, it follows `APP_DEBUG` in the `local` environment. |
| `DEBUGBAR_MAX_REQUESTS` | `100` | How many recent requests to keep. Older ones are dropped. |
| `DEBUGBAR_SLOW_QUERY_MS` | `100` | Queries that take at least this many milliseconds are flagged as slow. |
| `DEBUGBAR_QUERY_SOURCES` | `true` | Show the file and line in your application that ran each query. It needs a build with debug info, as `laravel serve` makes. Turn it off to skip the lookup. |
| `DEBUGBAR_EXCEPT` | none | Comma-separated path prefixes to leave alone, such as `/up,/metrics`. Matching requests are neither recorded nor given a bar. |

You can also change any setting in code. Your application's `with_config` runs after the package's defaults are loaded, so it wins:

```rust
use laravel_rust_debug_bar::DebugbarConfig;

Application::configure()
    .with_config(|config, _| {
        config.section_mut::<DebugbarConfig>().except.push("/admin".into());
    })
```

### Keeping the bar off a page

The bar is added by the `InjectDebugbar` middleware, which also links redirects to the page they lead to. To keep recording requests (for example, to read them from the [JSON endpoints](#json-endpoints)) but never add the bar to pages, remove the middleware:

```rust
use laravel_rust_debug_bar::InjectDebugbar;

Application::configure()
    .with_middleware(|middleware, _| {
        middleware.remove::<InjectDebugbar>();
    })
```

## Using the debugbar

**The bar** sits along the bottom of the page. From left to right, with the panel closed:

- **▴ / ▾** opens or closes the panel, and **–** minimizes the bar to a small pill in the bottom-left corner.
- **Requests** opens the request history (see below), and **◐ ☀ ☾** switches the theme between System, Light, and Dark.
- **The stats** for the request: method and path with its status, total time, query count and time, cache hits and misses, log count, and the number of HTTP calls, mails, and jobs when there were any. Flags call out **duplicate queries**, **slow queries**, and **errors**. Click any stat to open its tab.

While the panel is open, the request history and theme buttons move to the top-right of the panel. Nothing is ever placed in the bottom-right corner of the screen, because on macOS that is often a hot corner (Quick Note) and can't be clicked.

**The panel** opens above the bar. Drag its top edge to resize it, and press <kbd>Esc</kbd> to close it. Its tabs:

| Tab | Shows |
| --- | --- |
| Request | Method, path, route, status, duration, start time, request ID, a link to the raw JSON, and a summary of everything below. |
| Timeline | Every traced span as a waterfall: queries in blue, cache and Redis in orange, HTTP calls, mail, and jobs in green, and everything else in gray. Each row also names its kind, so color is never the only cue. Hover or focus a bar for its start time and duration. |
| Queries | Each query with its table, start time, duration, and the file and line in your application that ran it. Repeated queries are grouped at the top as possible N+1 problems, with every place that ran them, and get a light highlight in the list; **Repeated only** narrows the list to them. Slow, failed, and repeated queries are flagged. Queries show `?` where their values go, because Laravel for Rust records queries without their values. |
| Cache | Each cache operation (get, put, forget, …) with its key, store, and whether it hit, missed, or failed. |
| Redis | Each Redis command your code ran (`GET`, `SET`, `INCR`, …), with its duration and whether it failed. Keys and values aren't shown, because the framework records only the command name. Commands only appear when your code calls `redis::` or when the cache, session, or queue uses the `redis` driver. |
| HTTP | Outgoing HTTP calls, with method, URL, status, and duration. |
| Mail | Each mail rendered and sent: the mailable, mailer, recipient count, and duration. The email itself (subject, body, and addresses) isn't shown, because the framework doesn't record it; to read it, send local mail to a catcher such as [Mailpit](https://mailpit.axllent.org). |
| Jobs | Jobs that **ran** during the request: ones run with `dispatch_sync`, or every job when `QUEUE_CONNECTION=sync`. A job sent to a real queue (`database`, `redis`, `sqs`) runs later in `laravel queue:work`, outside the request, so it isn't listed; with the `database` queue, the dispatch itself shows in Queries as an `insert into "jobs"`. To see a job's queries, logs, and mail here while developing, set `QUEUE_CONNECTION=sync`. |
| Logs | Log lines written during the request, with their level, target, and fields. |

**The request history** lists every request the page has made since it loaded: the page itself, Inertia visits, AJAX calls, Inertia prefetches, and form submissions. A form submission answers with a redirect, so it is listed as a **Redirect** just before the page it led to; pick it to see the queries that saved the form. The bar switches to each new request as it arrives. Pick an earlier request to look at it, and following pauses until you choose **Follow the latest**. Prefetches are listed but not switched to, since you may never open the page they fetched. When Inertia does show a page it already has, a prefetched one or one reached with the back button, it sends no request, so the bar switches to the request that fetched that page.

The panel's open state, active tab, height, and theme are remembered in your browser between page loads.

## How it works

1. **Collecting.** The provider adds a tracing layer through `app.logging().layer(..)`. It listens to the spans Laravel for Rust emits for each request (`laravel::request`, `laravel::db`, `laravel::cache`, `laravel::redis`, `laravel::http::client`, `laravel::mail`, `laravel::queue`) and to log events, and builds a profile of the request. Its own filter receives debug-level spans whatever your `LOG_LEVEL` is.
2. **Storing.** When the request finishes, its profile is kept in memory under its request ID, the same ID Laravel sends in the `X-Request-Id` response header. Only the most recent `DEBUGBAR_MAX_REQUESTS` are kept, and they are gone when the application restarts.
3. **Injecting.** The `InjectDebugbar` middleware adds one `<script type="module">` tag to full HTML pages, before the page's own first script in `<head>`. Module scripts run in the order they appear, so the debugbar starts watching before your application makes its first request, such as the one for Inertia's deferred props. It leaves everything else alone: Inertia JSON responses, HTML fragments without a `</body>`, JSON, compressed or streamed responses, and pages over 8 MB.
4. **Showing.** The script fetches the profile and draws the bar inside a shadow root, so your page's CSS and the debugbar's can't affect each other. It then watches the page's `fetch` and `XMLHttpRequest` calls and reads `X-Request-Id` from each response to follow Inertia visits and AJAX requests.
5. **Following redirects.** The browser follows a redirect without telling the page's scripts, so when a request answers with one, the middleware remembers its ID in a `laravel_debugbar_redirect` cookie that lasts a minute. The next request reports those IDs in an `X-Debugbar-Redirected-From` header and clears the cookie, and the bar adds the redirecting requests to the history. The cookie holds only request IDs, and the middleware ignores any value that isn't one.

The interface is plain JavaScript and CSS (ES modules, no framework, no build step), served from the crate with `laravel::embed!`.

### JSON endpoints

The bar reads two endpoints, which you may use directly too:

| Endpoint | Returns |
| --- | --- |
| `GET /_debugbar/requests` | The stored requests, newest first, each with its summary. |
| `GET /_debugbar/requests/{id}` | One request's full profile, or `404` once it has been dropped. |

Both respond with `Cache-Control: no-store`. The debugbar never records its own requests.

## Security

The debugbar shows SQL, cache keys, log messages and their fields, and the URLs your application calls. **Its endpoints have no authentication:** anyone who can reach the application while the debugbar is on can read every stored request. Keep it to your own machine:

- Leave `DEBUGBAR_ENABLED` unset in shared environments, and set it to `true` only on servers no one else can reach.
- It can't be turned on in `production`: forcing it with `DEBUGBAR_ENABLED=true` stops the application from starting.
