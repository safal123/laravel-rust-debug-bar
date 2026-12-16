use laravel::axum::body::{Body, HttpBody, to_bytes};
use laravel::axum::http::{self, StatusCode};
use laravel::http::{Middleware, Next, Request, Response, header};
use laravel::url;

use crate::DebugbarConfig;

/// Pages larger than this are sent as they are, without the debugbar.
const MAX_PAGE_BYTES: u64 = 8 * 1024 * 1024;

/// Adds the debugbar's script to the end of every full HTML page.
///
/// Inertia visits after the first page load, JSON, redirects, fragments without a `</body>`, and
/// streamed or compressed responses pass through untouched. Applications may remove it with
/// `middleware.remove::<InjectDebugbar>()`.
pub struct InjectDebugbar {
    config: DebugbarConfig,
}

impl InjectDebugbar {
    pub fn new(config: &DebugbarConfig) -> Self {
        Self { config: config.clone() }
    }

    fn request_id(&self, request: &Request) -> Option<String> {
        if request.header("x-inertia").is_some() || self.config.ignores(request.path()) {
            return None;
        }

        request.id().map(str::to_owned)
    }
}

impl Middleware for InjectDebugbar {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let id = self.request_id(&request);
        let response = next.run(request).await;

        match id {
            Some(id) if is_full_page(&response) => inject(response, &script_tag(&id, &self.config)).await,
            _ => Ok(response),
        }
    }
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
    let Some(end) = page.to_ascii_lowercase().rfind("</body>") else {
        return Ok(Response::from_http(http::Response::from_parts(parts, Body::from(page))));
    };

    let mut injected = String::with_capacity(page.len() + 512);
    injected.push_str(&page[..end]);
    injected.push_str(tag);
    injected.push_str(&page[end..]);

    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.remove(header::ETAG);

    Ok(Response::from_http(http::Response::from_parts(
        parts,
        Body::from(injected),
    )))
}

// The stylesheet loads inside the bar's shadow root, so it and the page can't restyle each other.
// The ignored paths let the page skip the same Inertia and AJAX requests the server doesn't record...
fn script_tag(id: &str, config: &DebugbarConfig) -> String {
    format!(
        r#"<script type="module" src="{script}" data-debugbar data-request-id="{id}" data-endpoint="{endpoint}" data-stylesheet="{stylesheet}" data-ignore="{ignore}"></script>"#,
        script = escape(&url::vendor_asset("debugbar", "debugbar.js")),
        id = escape(id),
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
