use std::sync::Arc;

use laravel::container::Inject;
use laravel::prelude::*;
use serde::Serialize;

use crate::profile::{Profile, Summary};
use crate::store::Store;

/// `GET /_debugbar/requests`: the recorded requests, newest first, without their details.
pub async fn index(store: Inject<Store>) -> Response {
    let profiles = store.latest(usize::MAX);
    let requests: Vec<_> = profiles
        .iter()
        .map(|profile| RequestListing::from(&**profile))
        .collect();

    uncached(Json(requests))
}

/// `GET /_debugbar/requests/{id}`: everything recorded about one request.
pub async fn show(Params(id): Params<String>, store: Inject<Store>) -> laravel::Result<Response> {
    let profile: Arc<Profile> = store.find(&id).or_abort(404)?;

    Ok(uncached(Json(profile)))
}

#[derive(Serialize)]
struct RequestListing<'a> {
    id: &'a str,
    method: &'a str,
    path: &'a str,
    route: Option<&'a str>,
    status: Option<u16>,
    started_at: u64,
    duration_ms: f64,
    summary: &'a Summary,
}

impl<'a> From<&'a Profile> for RequestListing<'a> {
    fn from(profile: &'a Profile) -> Self {
        Self {
            id: &profile.id,
            method: &profile.method,
            path: &profile.path,
            route: profile.route.as_deref(),
            status: profile.status,
            started_at: profile.started_at,
            duration_ms: profile.duration_ms,
            summary: &profile.summary,
        }
    }
}

// A profile changes nothing once stored, but the list grows with every request...
fn uncached(json: impl IntoResponse) -> Response {
    Response::new(json).with_header("cache-control", "no-store")
}
