use laravel::axum::body::{Body, HttpBody, to_bytes};
use laravel::axum::http::{self, StatusCode};
use laravel::cookie::Cookie;
use laravel::http::{Middleware, Next, Request, Response, header};
use laravel::time::ToSpan;
use laravel::url;

use crate::DebugbarConfig;

/// Pages larger than this are sent as they are, without the debugbar.
const MAX_PAGE_BYTES: u64 = 8 * 1024 * 1024;

/// Carries the IDs of requests that answered with a redirect to the request that follows it.
const REDIRECT_COOKIE: &str = "laravel_debugbar_redirect";

/// The header that tells the page which requests redirected to this one.
const REDIRECTED_FROM_HEADER: &str = "x-debugbar-redirected-from";

/// A chain longer than this is a redirect loop; only its latest requests are kept.
const MAX_REDIRECTS: usize = 5;

/// Adds the debugbar's script to every full HTML page, and links redirects to the
/// request they led to so the debugbar can show a form submission along with the page after it.
///
/// Inertia visits after the first page load, JSON, redirects, fragments without a `</body>`, and
/// streamed or compressed responses get no script. Applications may remove it with
/// `middleware.remove::<InjectDebugbar>()`.
pub struct InjectDebugbar {
    config: DebugbarConfig,
}

impl InjectDebugbar {
    pub fn new(config: &DebugbarConfig) -> Self {
        Self { config: config.clone() }
    }
}

impl Middleware for InjectDebugbar {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if self.config.ignores(request.path()) {
            return Ok(next.run(request).await);
        }

        let Some(id) = request.id().map(str::to_owned) else {
            return Ok(next.run(request).await);
        };
        let is_inertia = request.header("x-inertia").is_some();
        let mut redirects = redirected_from(&request);
        let response = next.run(request).await;

        if response.status().is_redirection() {
            redirects.push(id);
            return Ok(response.with_cookie(redirect_cookie(&redirects)));
        }

        let response = if redirects.is_empty() {
            response
        } else {
            response
                .with_header(REDIRECTED_FROM_HEADER, redirects.join(","))
                .without_cookie(Cookie::new(REDIRECT_COOKIE, "").path("/"))
        };

        if is_inertia || !is_full_page(&response) {
            return Ok(response);
        }

        inject(response, &script_tag(&id, &redirects, &self.config)).await
    }
}

// The cookie comes back from the browser, so only well-formed request IDs are trusted...
fn redirected_from(request: &Request) -> Vec<String> {
    let Some(cookie) = request.cookie(REDIRECT_COOKIE) else {
        return Vec::new();
    };
    let ids: Vec<String> = cookie
        .split('.')
        .filter(|id| is_request_id(id))
        .map(str::to_owned)
        .collect();

    ids[ids.len().saturating_sub(MAX_REDIRECTS - 1)..].to_vec()
}

fn is_request_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn redirect_cookie(redirects: &[String]) -> Cookie {
    Cookie::new(REDIRECT_COOKIE, redirects.join("."))
        .path("/")
        .max_age(1.minutes())
}

fn is_full_page(response: &Response) -> bool {
    let status = response.status();
    let headers = response.headers();
    let has_body = !matches!(status, StatusCode::NO_CONTENT | StatusCode::PARTIAL_CONTENT)
        && (status.is_success() || status.is_client_error() || status.is_server_error());
    let is_html = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/html"));
    let is_buffered = response
        .body()
        .size_hint()
        .exact()
        .is_some_and(|size| size <= MAX_PAGE_BYTES);

    has_body && is_html && is_buffered && !headers.contains_key(header::CONTENT_ENCODING)
}

/// Where the script goes in a full page: before the page's own first script in `<head>`, so it
/// runs first and sees the requests the page makes while starting, such as Inertia's deferred
/// props. Module scripts run in the order they appear. A page without a `<head>` gets it before
/// its last `</body>`, and a fragment without a `</body>` gets none.
fn script_position(page: &str) -> Option<usize> {
    let lowercase = page.to_ascii_lowercase();
    let body_end = lowercase.rfind("</body>")?;

    let Some(head_end) = lowercase.find("</head>").filter(|&end| end < body_end) else {
        return Some(body_end);
    };

    Some(lowercase[..head_end].find("<script").unwrap_or(head_end))
}

async fn inject(response: Response, tag: &str) -> laravel::Result<Response> {
    let (mut parts, body) = response.into_http().into_parts();
    let bytes = to_bytes(body, MAX_PAGE_BYTES as usize)
        .await
        .map_err(|error| laravel::Error::msg(format!("couldn't read the page to add the debugbar: {error}")))?;

    let page = match String::from_utf8(bytes.to_vec()) {
        Ok(page) => page,
        Err(_) => {
            return Ok(Response::from_http(http::Response::from_parts(
                parts,
                Body::from(bytes),
            )));
        }
    };
    let Some(at) = script_position(&page) else {
        return Ok(Response::from_http(http::Response::from_parts(parts, Body::from(page))));
    };

    let mut injected = String::with_capacity(page.len() + 512);
    injected.push_str(&page[..at]);
    injected.push_str(tag);
    injected.push_str(&page[at..]);

    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.remove(header::ETAG);

    Ok(Response::from_http(http::Response::from_parts(
        parts,
        Body::from(injected),
    )))
}

// The stylesheet loads inside the bar's shadow root, so it and the page can't restyle each other.
// The ignored paths let the page skip the same Inertia and AJAX requests the server doesn't record...
fn script_tag(id: &str, redirects: &[String], config: &DebugbarConfig) -> String {
    format!(
        r#"<script type="module" src="{script}" data-debugbar data-request-id="{id}" data-redirected-from="{redirects}" data-endpoint="{endpoint}" data-stylesheet="{stylesheet}" data-ignore="{ignore}"></script>"#,
        script = escape(&url::vendor_asset("debugbar", "debugbar.js")),
        id = escape(id),
        redirects = escape(&redirects.join(",")),
        endpoint = escape(&url::to("/_debugbar/requests")),
        stylesheet = escape(&url::vendor_asset("debugbar", "debugbar.css")),
        ignore = escape(&config.ignored_paths().collect::<Vec<_>>().join(",")),
    )
}

fn escape(attribute: &str) -> String {
    attribute
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
