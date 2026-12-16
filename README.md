# Laravel Debugbar for Rust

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

You don't need to turn the debugbar off before deploying: it is on only where it is safe by default.

| Environment | `APP_DEBUG` | `DEBUGBAR_ENABLED` | Debugbar |
| --- | --- | --- | --- |
| `local` | `true` | not set | **On** |
| `local` | `false` | not set | Off |
| `testing`, `staging`, … | any | not set | Off |
| anything but `production` | any | `true` | **On** |
| any | any | `false` | Off |
| `production` | any | not set or `false` | Off |
| `production` | any | `true` | **The application refuses to start** |

When it is off, the provider registers nothing at all: no routes, no middleware, no assets, and no tracing layer.

## Configuration

Every setting has an environment variable:

| Variable | Default | |
| --- | --- | --- |
| `DEBUGBAR_ENABLED` | not set | Turn the debugbar on or off. Not set, it follows `APP_DEBUG` in the `local` environment. |
| `DEBUGBAR_MAX_REQUESTS` | `100` | How many recent requests to keep. Older ones are dropped. |
| `DEBUGBAR_SLOW_QUERY_MS` | `100` | Queries that take at least this many milliseconds are flagged as slow. |
| `DEBUGBAR_QUERY_SOURCES` | `true` | Show the file and line in your application that ran each query. Turn it off to skip the lookup. |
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
| Queries | Each query with its table, start time, duration, and the file and line in your application that ran it. Repeated queries are grouped at the top as possible N+1 problems, with every place that ran them, and get a light highlight in the list; **Repeated only** narrows the list to them. Slow, failed, and repeated queries are flagged. |
| Cache, Redis | Each operation with its key, store, and whether it hit or missed. |
| HTTP, Mail, Jobs | Outgoing HTTP calls, mail rendered and sent, and jobs that ran during the request. |
| Logs | Log lines written during the request, with their level, target, and fields. |

**The request history** lists every request the page has made since it loaded: the page itself, Inertia visits, AJAX calls, Inertia prefetches, and form submissions. A form submission answers with a redirect, so it is listed as a **Redirect** just before the page it led to; pick it to see the queries that saved the form. The bar switches to each new request as it arrives. Pick an earlier request to look at it, and following pauses until you choose **Follow the latest**. Prefetches are listed but not switched to, since you may never open the page they fetched. When Inertia does show a page it already has, a prefetched one or one reached with the back button, it sends no request, so the bar switches to the request that fetched that page.

The panel's open state, active tab, height, and theme are remembered in your browser between page loads.

## How it works

1. **Collecting.** The provider adds a tracing layer through `app.logging().layer(..)`. It listens to the spans Laravel for Rust emits for each request (`laravel::request`, `laravel::db`, `laravel::cache`, `laravel::redis`, `laravel::http::client`, `laravel::mail`, `laravel::queue`) and to log events, and builds a profile of the request. Its own filter receives debug-level spans whatever your `LOG_LEVEL` is.
2. **Storing.** When the request finishes, its profile is kept in memory under its request ID, the same ID Laravel sends in the `X-Request-Id` response header. Only the most recent `DEBUGBAR_MAX_REQUESTS` are kept, and they are gone when the application restarts.
3. **Injecting.** The `InjectDebugbar` middleware adds one `<script type="module">` tag before the closing `</body>` of full HTML pages. It leaves everything else alone: Inertia JSON responses, HTML fragments without a `</body>`, JSON, compressed or streamed responses, and pages over 8 MB.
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

## Limitations

- **SQL without values.** Queries show `?` placeholders where their bound values go, because Laravel for Rust records queries without them.
- **Query sources need debug info.** The file and line come from the call stack when the query starts, so they need a build with debug info, as `cargo build` and `laravel serve` make by default. The first lookup after the server starts loads that debug info, which takes a moment; after that, each takes a few microseconds. Queries the framework runs on its own, such as loading the session, have no source in your code. A query run from a `macro_rules!` macro in your application shows the line inside the macro.
- **Requests made before the bar starts.** The bar starts once the page has loaded, so an Inertia request fired while the page is starting (such as one for deferred props) is not in the history.
- **Work in other processes.** Jobs sent to a queue worker run in that worker, not in the request, so they don't appear.
- **One process.** Profiles are kept in the memory of the process that served the request. That suits `laravel serve`; behind several processes, the bar may ask the wrong one for a profile.

## Developing the package

Run the package's tests:

```shell
cargo test
cargo clippy --all-targets
```

The interface lives in `public/`, and changes to it show up on the next page load, with no build step:

```
public/
├── debugbar.css         the styles, loaded inside the shadow root
├── debugbar.js          the entry point: finds its <script> tag and mounts the bar
└── js/
    ├── app.js           mounting, state, request history, and rendering
    ├── bar.js           the bar and the minimized pill
    ├── panel.js         the panel: tab list, active tab, and resizing
    ├── history.js       watching fetch and XMLHttpRequest for requests
    ├── history-menu.js  the request history menu
    ├── theme.js         the System, Light, and Dark theme button
    ├── components.js    tables, status flags, and SQL shared by the tabs
    ├── api.js, dom.js, format.js, state.js
    └── tabs/            one file per tab
```

`debugbar.js` is loaded with a content hash in its URL, so browsers cache it until it changes. The modules it imports are requested without one, so the browser revalidates them on each page load and never runs a stale copy.

### Choices that differ from the package guide

The package follows the [Laravel for Rust package guide](https://laravel.com/rust/docs/packages), with one deliberate difference: its `/_debugbar` routes are registered with `app.routing().routes(..)` instead of in the `web` middleware group. The bar calls them on every page and request, and outside the `web` group those calls don't start sessions or set cookies.

## License

MIT. See [LICENSE](LICENSE).
