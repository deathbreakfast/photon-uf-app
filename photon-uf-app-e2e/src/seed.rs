//! Harness-only seed endpoint for Playwright.

use std::sync::atomic::{AtomicBool, Ordering};

use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;

use crate::e2e_valence::{e2e_confirmations, e2e_fixtures, publish_fixture_events};
use crate::gate_demos::{write_e2e_auth_kind, E2eAuthKind};

#[derive(Debug, Deserialize)]
pub struct SeedRequest {
    /// `anonymous` | `admin` | `outsider` | `unverified` | `viewer` | `ops_viewer` | `kenji` |
    /// `ada` | `runner`
    #[serde(default = "default_auth")]
    pub auth: String,
}

fn default_auth() -> String {
    E2eAuthKind::Anonymous.as_str().to_string()
}

pub async fn seed_data(
    session: tower_sessions::Session,
    Json(body): Json<SeedRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let kind = E2eAuthKind::parse(&body.auth);
    write_e2e_auth_kind(&session, kind)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let fixtures = e2e_fixtures();
    Ok(Json(serde_json::json!({
        "ok": true,
        "auth": kind.as_str(),
        "fixtures": {
            "topic_name": fixtures.topic_name,
            "subscription_id": fixtures.subscription_id,
            "event_id": fixtures.event_id,
            "orders_topic": fixtures.orders_topic,
            "order_event_id": fixtures.order_event_id,
            "order_key": fixtures.order_key,
            "search_key": fixtures.search_key,
            "orders_total": fixtures.orders_total,
            "expired_event_id": fixtures.expired_event_id,
            "order_confirmations": e2e_confirmations(&fixtures.order_key),
            "stalled_subscription_id": fixtures.stalled_subscription_id,
            "failing_subscription_id": fixtures.failing_subscription_id,
            "backlog_subscription_id": fixtures.backlog_subscription_id,
            "bulk_topic": fixtures.bulk_topic,
            "bulk_total": fixtures.bulk_total,
            "quiet_topic": fixtures.quiet_topic,
        }
    })))
}

#[derive(Debug, Deserialize)]
pub struct PublishRequest {
    /// `ops` | `stall` | `fail` | `backlog`
    pub topic: String,
    /// Events to publish.
    #[serde(default = "default_count")]
    pub count: u32,
}

const fn default_count() -> u32 {
    1
}

/// Publish fixture events so a test can arrange its own waiting counts.
pub async fn publish_events(
    Json(body): Json<PublishRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    publish_fixture_events(&body.topic, body.count.min(50))
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

/// While set, the Subscriptions, Topics and Events list server fns fail as if Photon's event
/// store were down. Only browser calls go through it; the server render calls them directly.
static READ_FAULT: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Deserialize)]
pub struct ReadFaultRequest {
    /// Turn the fault on or off.
    pub on: bool,
}

/// Turn the list read fault on or off.
pub async fn set_read_fault(Json(body): Json<ReadFaultRequest>) -> Json<serde_json::Value> {
    READ_FAULT.store(body.on, Ordering::SeqCst);
    Json(serde_json::json!({ "ok": true, "on": body.on }))
}

/// The list server fns the read fault breaks, without underscores so either URL casing
/// matches.
const FAULTED_FNS: [&str; 3] = ["getsubscriptions", "gettopics", "geteventspage"];

/// Whether `path` is a call to one of [`FAULTED_FNS`] (`/api/get_topics123…`), not a
/// longer name that starts the same way (`get_topic`, `get_subscription`).
fn is_faulted_call(path: &str) -> bool {
    let Some(endpoint) = path.strip_prefix("/api/") else {
        return false;
    };
    let endpoint = endpoint.to_ascii_lowercase().replace('_', "");
    FAULTED_FNS.iter().any(|f| {
        endpoint
            .strip_prefix(f)
            .is_some_and(|tail| !tail.starts_with(|c: char| c.is_ascii_alphabetic()))
    })
}

/// Answers a faulted list call with the error Photon gives when its store doesn't answer,
/// encoded the way server fns send errors.
pub async fn read_fault_layer(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let path = req.uri().path().to_string();
    let faulted = READ_FAULT.load(Ordering::SeqCst) && is_faulted_call(&path);
    if !faulted {
        return next.run(req).await;
    }
    let error =
        leptos::prelude::ServerFnError::new("Failed to load admin snapshot: e2e read fault");
    let body = leptos::server_fn::error::FromServerFnError::ser(&error);
    axum::response::Response::builder()
        .status(StatusCode::INTERNAL_SERVER_ERROR)
        .header(leptos::server_fn::error::SERVER_FN_ERROR_HEADER, path)
        .body(axum::body::Body::from(body))
        .unwrap_or_default()
}
