//! Leptos server functions for Photon UI.
//!
//! DTOs and pure mapping helpers live in [`photon_backend`] so contracts stay
//! unit/integration-testable without the host UI graph. Photon IO for ops reads
//! lives in [`photon_backend::ops`] (feature `ops`). Server functions run on
//! SSR only and use Photon request context for IO (Chronon/Boson-shaped: no
//! Valence ops projection).
//!
//! ## Security map
//!
//! - Every ops-UI server fn requires an authenticated session.
//! - Reads are gated per resource as the session actor through
//!   [`uf_product::access::require`]: View on the topic for its events and event details,
//!   View on the subscription for its read state. Cross-topic reads (dashboard, recent
//!   events, the unfiltered events list) keep only topics the reader can View.
//! - The topic and subscription lists show every resource with the reader's role
//!   ("No access" where nothing); a No access row carries only its name and topic.
//! - Run and Edit checks for actions go through [`require_topic`] and
//!   [`require_subscription`]. Hosts without an access backend fail closed. Subscription
//!   actions check the subscription: Run for replay and retry now, Edit for pause, resume,
//!   skip to latest and redeliver. Publishing a test event checks Run on the topic. Photon
//!   records the session user as `by` with each subscription action, and a test event carries
//!   the session actor, so nothing here runs as System. Handlers still run on Photon's
//!   executor with the event's actor, so a replay or redelivery stays in the subscriber's
//!   context. Dead-letter reads need View on the subscription.
//! - Catalog, subscription, and event reads come from Photon (`admin_snapshot`,
//!   registry, `list_*`, `get_event`).
//! - Event payloads leave the server with personal fields (the topic schema's
//!   `"x-personal": true` marks) and a publishing person's id masked. [`reveal_event_fields`]
//!   returns the real values only after View on the topic and a recorded reason, and writes
//!   the reveal to the topic's reveal log ([`get_reveal_log`], topic owners only) as the
//!   session actor.
//! - [`redeliver_event`] needs Edit on the subscription.
//! - Path/query ids are rejected when blank, oversized, or containing `/` `\`,
//!   controls, or `.` / `..` (`photon_backend::validate_*`).
//!
//! ## Errors
//!
//! Fallible ops return [`ServerFnError`] (Leptos boundary). Blank path/query ids
//! are rejected by `photon_backend::validate_*` as [`photon_backend::PhotonIdError`]
//! and mapped with operation context. Missing session and missing Photon context
//! use [`photon_backend::ops::require_session_user`] and
//! [`photon_backend::ops::require_photon`]. Photon IO failures are also
//! `ServerFnError` strings at this boundary. Pause and resume refuse with
//! [`crate::errors::stale_error`] when someone already did it. Pages never show these
//! strings: [`crate::errors::friendly_error`] turns each into a title and a sentence.

use leptos::prelude::*;
pub use photon_backend::{
    DashboardStats, DeadLetter, DeliveryRow, DeliveryState, EventDetail, EventSummary, EventsPage,
    EventsQuery, EventsRange, PayloadField, PublishedBy, ReplayPreviewSummary, RevealReason,
    RevealRecordRow, RevealedFields, SchemaField, SubscriptionHealth, SubscriptionSummary,
    TopicSummary, WaitingEvents, EVENTS_PAGE_SIZE, MASKED_VALUE, MAX_EVENTS_PAGE,
};

/// App-wide admin permission name
/// (manifest: [`crate::permissions::PhotonPermission::PhotonAdmin`]). Its holders' group
/// is the default owner of every topic and subscription bundle.
pub const PHOTON_ADMIN_PERMISSION: &str = "PhotonAdmin";

/// A topic in the topics list, with what the reader can do on it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TopicRow {
    /// The topic. Counts and schema are blank when `access` is No access.
    pub topic: TopicSummary,
    /// The reader's role: Owner, Can run, Can view, or No access.
    pub access: String,
    /// The team that owns it: its first owner other than the default admin group, else
    /// [`crate::permissions::DEFAULT_OWNER_LABEL`].
    pub owner: String,
}

/// A subscription in the subscriptions list, with what the reader can do on it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SubscriptionRow {
    /// The subscription. Read state is blank when `access` is No access.
    pub sub: SubscriptionSummary,
    /// The reader's role: Owner, Can edit, Can run, Can view, or No access.
    pub access: String,
    /// The team that owns it: its first owner other than the default admin group, else
    /// [`crate::permissions::DEFAULT_OWNER_LABEL`].
    pub owner: String,
    /// Every owner, for "ask an owner" lines.
    pub owners: Vec<String>,
    /// Whether the reader, or a team or group they're in, owns it or can edit it (not through
    /// the Photon admins' default ownership). The list puts these first within each health.
    #[serde(default)]
    pub yours: bool,
}

/// The dashboard's counts, with how many topics and subscriptions the reader can see in full.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DashboardSummary {
    /// Totals, plus the 24-hour events and Needs attention the reader can View.
    pub stats: DashboardStats,
    /// Topics the reader can View.
    pub topics_in_full: u32,
    /// Subscriptions the reader can View.
    pub subscriptions_in_full: u32,
}

impl DashboardSummary {
    /// "You can see 0 of 6 subscriptions and 0 of 4 topics in full.", or `None` when the
    /// reader can see everything.
    #[must_use]
    pub fn partial_line(&self) -> Option<String> {
        let subs = self.stats.subscription_count;
        let topics = self.stats.topic_count;
        if self.subscriptions_in_full >= subs && self.topics_in_full >= topics {
            return None;
        }
        let noun = |n: u32, one: &str, many: &str| {
            if n == 1 {
                one.to_string()
            } else {
                many.to_string()
            }
        };
        Some(format!(
            "You can see {} of {subs} {} and {} of {topics} {} in full.",
            self.subscriptions_in_full,
            noun(subs, "subscription", "subscriptions"),
            self.topics_in_full,
            noun(topics, "topic", "topics"),
        ))
    }
}

/// How long events may wait with nothing handled before a subscription reads as Stalled.
///
/// Hosts may provide this as Leptos context; without it Photon uses five minutes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StallAfter(pub std::time::Duration);

impl TopicRow {
    /// Whether the reader holds anything on this topic.
    #[must_use]
    pub fn has_access(&self) -> bool {
        self.access != crate::permissions::NO_ACCESS
    }

    /// Whether the reader may publish a test event on it (Run).
    #[must_use]
    pub fn can_run(&self) -> bool {
        matches!(self.access.as_str(), "Owner" | "Can run")
    }
}

impl SubscriptionRow {
    /// Whether the reader holds anything on this subscription.
    #[must_use]
    pub fn has_access(&self) -> bool {
        self.access != crate::permissions::NO_ACCESS
    }

    /// Whether the reader may replay it or retry now (Run).
    #[must_use]
    pub fn can_run(&self) -> bool {
        matches!(self.access.as_str(), "Owner" | "Can edit" | "Can run")
    }

    /// Whether the reader may pause, resume or skip it (Edit).
    #[must_use]
    pub fn can_edit(&self) -> bool {
        matches!(self.access.as_str(), "Owner" | "Can edit")
    }
}

/// Picks the owner shown on a subscription from its owner rows (`(label, default_owner)`).
#[must_use]
pub fn owner_label(owners: &[(String, bool)]) -> String {
    owners
        .iter()
        .find(|(_, default_owner)| !default_owner)
        .or_else(|| owners.first())
        .map_or_else(
            || crate::permissions::DEFAULT_OWNER_LABEL.to_string(),
            |(label, _)| label.clone(),
        )
}

/// Parses the Replay dialog's choice: `seq` (start after that seq), `time` (RFC 3339) or
/// `event` (an event id).
///
/// # Errors
///
/// An error naming the field when `kind` is unknown or the seq isn't a number.
pub fn replay_point(kind: &str, value: &str) -> Result<photon_backend::ReplayPoint, String> {
    let value = value.trim();
    match kind {
        "seq" => value
            .parse::<i64>()
            .map(photon_backend::ReplayPoint::AfterSeq)
            .map_err(|_| "Replay sequence number must be a whole number".to_string()),
        "time" => Ok(photon_backend::ReplayPoint::Time(value.to_string())),
        "event" => Ok(photon_backend::ReplayPoint::Event(value.to_string())),
        _ => Err(format!("Unknown replay start `{kind}`")),
    }
}

/// A topic row for a reader with no access: the name only.
#[must_use]
pub fn redact_topic(topic: TopicSummary) -> TopicSummary {
    TopicSummary {
        topic_name: topic.topic_name,
        keyed_by: None,
        schema_json: String::new(),
        event_count_24h: 0,
        subscription_count: 0,
        worst_health: None,
        last_event_at: None,
    }
}

/// A subscription row for a reader with no access: the id, name and topic only.
#[must_use]
pub fn redact_subscription(sub: SubscriptionSummary) -> SubscriptionSummary {
    SubscriptionSummary {
        subscription_id: sub.subscription_id,
        subscription_name: sub.subscription_name,
        topic_name: sub.topic_name,
        ..SubscriptionSummary::default()
    }
}

#[cfg(feature = "ssr")]
fn map_ops_err(e: &photon_backend::ops::OpsError) -> ServerFnError {
    ServerFnError::new(e.to_string())
}

#[cfg(feature = "ssr")]
fn photon_from_context() -> Result<std::sync::Arc<photon::Photon>, ServerFnError> {
    photon_backend::ops::require_photon(leptos::context::use_context::<
        std::sync::Arc<photon::Photon>,
    >())
    .map_err(|e| map_ops_err(&e))
}

/// Require `action` on one topic as the session actor (fails closed without a backend).
///
/// # Errors
///
/// A `permission_denied::photon_topic.{name}.{action}` error when the reader lacks it.
#[cfg(feature = "ssr")]
pub async fn require_topic(topic_name: &str, action: &str) -> Result<(), ServerFnError> {
    uf_product::access::require(&crate::permissions::topic_ref(topic_name), action).await
}

/// Require `action` on one subscription as the session actor (fails closed without a backend).
///
/// # Errors
///
/// A `permission_denied::photon_subscription.{id}.{action}` error when the reader lacks it.
#[cfg(feature = "ssr")]
pub async fn require_subscription(
    subscription_id: &str,
    action: &str,
) -> Result<(), ServerFnError> {
    uf_product::access::require(
        &crate::permissions::subscription_ref(subscription_id),
        action,
    )
    .await
}

/// Whether the reader holds `action` on `resource`; no backend or a failed check reads as no.
#[cfg(feature = "ssr")]
async fn reader_can(
    backend: Option<&std::sync::Arc<dyn uf_product::access::ResourceAccessBackend>>,
    resource: &uf_product::access::ResourceRef,
    action: &str,
) -> bool {
    let Some(backend) = backend else {
        return false;
    };
    match backend.can(resource, action).await {
        Ok(can) => can,
        Err(e) => {
            leptos::logging::warn!(
                "photon access check failed kind={} id={} action={action}: {e}",
                resource.kind,
                resource.id
            );
            false
        }
    }
}

/// The reader's role label on one resource, checking the strongest action first.
#[cfg(feature = "ssr")]
async fn reader_access(
    request: &RequestContexts,
    backend: Option<&std::sync::Arc<dyn uf_product::access::ResourceAccessBackend>>,
    resource: &uf_product::access::ResourceRef,
    has_edit: bool,
) -> &'static str {
    let actions: &[&str] = if has_edit {
        &["Maintain", "Edit", "Run", "View"]
    } else {
        &["Maintain", "Run", "View"]
    };
    for action in actions {
        request.restore();
        if reader_can(backend, resource, action).await {
            return crate::permissions::access_label(&[action]);
        }
    }
    crate::permissions::NO_ACCESS
}

/// Names of the topics the reader can View.
#[cfg(feature = "ssr")]
async fn viewable_topics(
    photon: &photon::Photon,
    request: &RequestContexts,
    backend: Option<&std::sync::Arc<dyn uf_product::access::ResourceAccessBackend>>,
) -> std::collections::HashSet<String> {
    let mut names = std::collections::HashSet::new();
    for desc in photon.registry().iter() {
        let name = desc.topic_name.to_string();
        let resource = crate::permissions::topic_ref(&name);
        request.restore();
        if reader_can(backend, &resource, "View").await {
            names.insert(name);
        }
    }
    names
}

#[cfg(feature = "ssr")]
fn require_session(ctx: &higgs::Higgs) -> Result<(), ServerFnError> {
    photon_backend::ops::require_session_user(ctx.session_user_id().map(String::as_str))
        .map_err(|e| map_ops_err(&e))
}

/// The label Photon records as `by` for an action: the session user's display name, or
/// their id when no profile name is readable.
#[cfg(feature = "ssr")]
async fn actor_label(ctx: &higgs::Higgs) -> Result<String, ServerFnError> {
    require_session(ctx)?;
    let id = ctx
        .session_user_id()
        .map_or("", |id| id.strip_prefix("user:").unwrap_or(id));
    let name = display_name(ctx, id).await;
    Ok(label_for(id, name.as_deref()))
}

/// `name` trimmed when it has text, else `id`.
#[cfg(feature = "ssr")]
fn label_for(id: &str, name: Option<&str>) -> String {
    name.map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or(id)
        .to_string()
}

/// The session user's Lepton profile display name, read as the session actor. `None` when
/// the user has no profile or it can't be read; the caller falls back to the id.
#[cfg(feature = "ssr")]
async fn display_name(ctx: &higgs::Higgs, id: &str) -> Option<String> {
    use valence::{RecordId, RecordPredicate};

    let v = ctx.valence().ok()?;
    let profile = lepton::generated::UserProfile::query(&v, valence::use_!(r"When you pause, resume, replay, retry or skip a Photon subscription, we **load your profile display name** to record who did it, so the subscription page can say who paused it."))
        .where_user(RecordPredicate::Equals(RecordId::new("user", id)))
        .first()
        .await
        .ok()??;
    Some(profile.display_name().to_string())
}

/// The stall threshold from [`StallAfter`] context, else five minutes.
#[cfg(feature = "ssr")]
fn stall_after() -> chrono::Duration {
    leptos::context::use_context::<StallAfter>()
        .and_then(|s| chrono::Duration::from_std(s.0).ok())
        .unwrap_or(photon_backend::DEFAULT_STALL_AFTER)
}

/// Owner labels of one resource as `(label, default_owner)`; empty when the backend can't
/// say (none wired, or the reader may not read its access).
#[cfg(feature = "ssr")]
async fn resource_owners(
    backend: Option<&std::sync::Arc<dyn uf_product::access::ResourceAccessBackend>>,
    resource: &uf_product::access::ResourceRef,
) -> Vec<(String, bool)> {
    let Some(backend) = backend else {
        return Vec::new();
    };
    match backend.access(resource).await {
        Ok(view) => view
            .entries
            .into_iter()
            .filter(|e| e.role == uf_product::access::Role::Owner)
            .map(|e| (e.principal.label, e.default_owner))
            .collect(),
        Err(e) => {
            leptos::logging::warn!(
                "photon owner lookup failed kind={} id={}: {e}",
                resource.kind,
                resource.id
            );
            Vec::new()
        }
    }
}

/// The request contexts an access backend reads the session from, captured while the
/// server fn still has them.
///
/// During SSR a long server fn can lose its owner's contexts partway through (each access
/// check reads `HiggsConfig` and the request parts again). [`Self::restore`] provides them
/// again on the current owner before the next backend call, so a list of many rows checks
/// every row as the reader instead of failing closed.
#[cfg(feature = "ssr")]
struct RequestContexts {
    higgs: Option<std::sync::Arc<higgs::HiggsConfig>>,
    parts: Option<http::request::Parts>,
}

#[cfg(feature = "ssr")]
impl RequestContexts {
    fn capture() -> Self {
        Self {
            higgs: leptos::context::use_context::<std::sync::Arc<higgs::HiggsConfig>>(),
            parts: leptos::context::use_context::<http::request::Parts>(),
        }
    }

    fn restore(&self) {
        if leptos::context::use_context::<std::sync::Arc<higgs::HiggsConfig>>().is_none() {
            if let Some(higgs) = &self.higgs {
                provide_context(std::sync::Arc::clone(higgs));
            }
        }
        if leptos::context::use_context::<http::request::Parts>().is_none() {
            if let Some(parts) = &self.parts {
                provide_context(parts.clone());
            }
        }
    }
}

/// A subscription as a row: the reader's role and its owners (`(label, default_owner)`).
#[cfg(feature = "ssr")]
fn subscription_row(
    sub: SubscriptionSummary,
    access: &str,
    owner_rows: &[(String, bool)],
    yours: bool,
) -> SubscriptionRow {
    let mut owners: Vec<String> = owner_rows.iter().map(|(l, _)| l.clone()).collect();
    if owners.is_empty() {
        owners.push(crate::permissions::DEFAULT_OWNER_LABEL.to_string());
    }
    SubscriptionRow {
        sub,
        access: access.to_string(),
        owner: owner_label(owner_rows),
        owners,
        yours,
    }
}

/// Ids of the subscriptions the reader's teams own, from
/// [`uf_product::access::ResourceAccessBackend::owned_by`]. Empty without a backend or a
/// session, or when the backend can't say, which leaves the list in its usual order.
#[cfg(feature = "ssr")]
async fn owned_subscriptions(
    ctx: &higgs::Higgs,
    backend: Option<&std::sync::Arc<dyn uf_product::access::ResourceAccessBackend>>,
) -> std::collections::HashSet<String> {
    let (Some(backend), Some(user)) = (backend, ctx.session_user_id()) else {
        return std::collections::HashSet::new();
    };
    let id = user.strip_prefix("user:").unwrap_or(user).to_string();
    let actor = uf_product::access::PrincipalRef {
        kind: uf_product::access::PrincipalKind::User,
        label: id.clone(),
        id,
    };
    match backend
        .owned_by(&actor, crate::permissions::PHOTON_SUBSCRIPTION_KIND)
        .await
    {
        Ok(ids) => ids.into_iter().collect(),
        Err(e) => {
            leptos::logging::warn!("photon owned_by failed: {e}");
            std::collections::HashSet::new()
        }
    }
}

/// Loads a subscription for an action, failing when the id names none.
#[cfg(feature = "ssr")]
async fn action_target(
    photon: &photon::Photon,
    id: &str,
    action: &str,
) -> Result<SubscriptionSummary, ServerFnError> {
    photon_backend::validate_subscription_id(id)
        .map_err(|e| ServerFnError::new(format!("{action} subscription: {e}")))?;
    let sub =
        photon_backend::ops::load_subscription_at(photon, id, chrono::Utc::now(), stall_after())
            .await
            .map_err(|e| map_ops_err(&e))?
            .ok_or_else(|| map_ops_err(&photon_backend::ops::OpsError::SubscriptionNotFound))?;
    Ok(sub)
}

// ============================================================================
// Server functions (SSR only)
// ============================================================================

/// Get dashboard stats: topic and subscription counts (every resource, as the lists show
/// them), events in the last 24 hours on topics the reader can View, and the Failing or
/// Stalled subscriptions the reader can View, with how many topics and subscriptions the
/// reader can View at all.
#[uf_product_macros::server]
pub async fn get_dashboard_stats() -> Result<DashboardSummary, ServerFnError> {
    // Read context before the first await: during SSR it can be gone later, and a View
    // check without it fails, which counted no subscriptions on some renders.
    let stall_after = stall_after();
    let request = RequestContexts::capture();
    let backend = uf_product::access::use_resource_access_backend();
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    let photon = photon_from_context()?;
    let viewable = viewable_topics(&photon, &request, backend.as_ref()).await;
    let now = chrono::Utc::now();
    let mut stats = photon_backend::ops::load_dashboard_stats_at(&photon, now, stall_after)
        .await
        .map_err(|e| map_ops_err(&e))?;
    let topics = photon_backend::ops::load_topics_at(&photon, now, stall_after)
        .await
        .map_err(|e| map_ops_err(&e))?;
    stats.event_count_24h = topics
        .iter()
        .filter(|t| viewable.contains(&t.topic_name))
        .map(|t| t.event_count_24h)
        .sum();
    let (subscriptions_in_full, need_attention) =
        viewable_subscriptions(&photon, now, stall_after, &request, backend.as_ref()).await?;
    stats.need_attention = need_attention;
    let topics_in_full = u32::try_from(
        topics
            .iter()
            .filter(|t| viewable.contains(&t.topic_name))
            .count(),
    )
    .unwrap_or(u32::MAX);
    Ok(DashboardSummary {
        stats,
        topics_in_full,
        subscriptions_in_full,
    })
}

/// How many subscriptions the reader can View, and how many of those are Failing or
/// Stalled. Health is hidden on the rest, so they don't count.
#[cfg(feature = "ssr")]
async fn viewable_subscriptions(
    photon: &photon::Photon,
    now: chrono::DateTime<chrono::Utc>,
    stall_after: chrono::Duration,
    request: &RequestContexts,
    backend: Option<&std::sync::Arc<dyn uf_product::access::ResourceAccessBackend>>,
) -> Result<(u32, u32), ServerFnError> {
    let subs = photon_backend::ops::list_subscriptions_at(photon, now, stall_after)
        .await
        .map_err(|e| map_ops_err(&e))?;
    let mut viewable = 0u32;
    let mut attention = 0u32;
    for sub in &subs {
        let resource = crate::permissions::subscription_ref(&sub.subscription_id);
        request.restore();
        if reader_can(backend, &resource, "View").await {
            viewable = viewable.saturating_add(1);
            if photon_backend::needs_attention(sub.health) {
                attention = attention.saturating_add(1);
            }
        }
    }
    Ok((viewable, attention))
}

/// Get recent events for the dashboard, on topics the reader can View.
#[uf_product_macros::server]
pub async fn get_recent_events(
    /// Maximum number of recent events to return.
    limit: u32,
) -> Result<Vec<EventSummary>, ServerFnError> {
    // Read context before the first await: during SSR it can be gone later.
    let request = RequestContexts::capture();
    let backend = uf_product::access::use_resource_access_backend();
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    let photon = photon_from_context()?;
    let viewable = viewable_topics(&photon, &request, backend.as_ref()).await;
    let events = photon_backend::ops::load_recent_events(&photon, limit)
        .await
        .map_err(|e| map_ops_err(&e))?;
    Ok(events
        .into_iter()
        .filter(|e| viewable.contains(&e.topic_name))
        .collect())
}

/// Get every topic (registry + Photon list counts) with the reader's role on each.
///
/// Topics the reader holds nothing on come back with only their name.
#[uf_product_macros::server]
pub async fn get_topics() -> Result<Vec<TopicRow>, ServerFnError> {
    let stall_after = stall_after();
    let request = RequestContexts::capture();
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    let photon = photon_from_context()?;
    let topics = photon_backend::ops::load_topics_at(&photon, chrono::Utc::now(), stall_after)
        .await
        .map_err(|e| map_ops_err(&e))?;
    let backend = uf_product::access::use_resource_access_backend();
    let mut checked = Vec::with_capacity(topics.len());
    for topic in topics {
        let resource = crate::permissions::topic_ref(&topic.topic_name);
        request.restore();
        let access = reader_access(&request, backend.as_ref(), &resource, false).await;
        let topic = if access == crate::permissions::NO_ACCESS {
            redact_topic(topic)
        } else {
            topic
        };
        checked.push((topic, access, resource));
    }
    // Owner lookups start together, as in get_subscriptions.
    request.restore();
    let owners = futures::future::join_all(
        checked
            .iter()
            .map(|(_, _, resource)| resource_owners(backend.as_ref(), resource)),
    )
    .await;
    Ok(checked
        .into_iter()
        .zip(owners)
        .map(|((topic, access, _), owner_rows)| TopicRow {
            topic,
            access: access.to_string(),
            owner: owner_label(&owner_rows),
        })
        .collect())
}

/// Get a single topic by name, with the reader's role and its owner. Needs View on the topic.
///
/// An unknown name returns `None` before the check: it has no bundle to check against, and the
/// topics list already shows every name.
#[uf_product_macros::server]
pub async fn get_topic(
    /// Name of the topic to look up.
    topic_name: String,
) -> Result<Option<TopicRow>, ServerFnError> {
    let stall_after = stall_after();
    let request = RequestContexts::capture();
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    let photon = photon_from_context()?;
    photon_backend::validate_topic_name(&topic_name)
        .map_err(|e| ServerFnError::new(format!("get topic: {e}")))?;
    let Some(topic) =
        photon_backend::ops::load_topic_at(&photon, &topic_name, chrono::Utc::now(), stall_after)
            .await
            .map_err(|e| map_ops_err(&e))?
    else {
        return Ok(None);
    };
    require_topic(&topic_name, "View").await?;
    let backend = uf_product::access::use_resource_access_backend();
    let resource = crate::permissions::topic_ref(&topic_name);
    let access = reader_access(&request, backend.as_ref(), &resource, false).await;
    request.restore();
    let owner_rows = resource_owners(backend.as_ref(), &resource).await;
    Ok(Some(TopicRow {
        topic,
        access: access.to_string(),
        owner: owner_label(&owner_rows),
    }))
}

/// Get every subscription (handler inventory + checkpoints via `admin_snapshot`) with the
/// reader's role on each.
///
/// Subscriptions the reader holds nothing on come back with only their id, name and topic.
#[uf_product_macros::server]
pub async fn get_subscriptions() -> Result<Vec<SubscriptionRow>, ServerFnError> {
    // Read context before the first await: during SSR it can be gone later.
    let stall_after = stall_after();
    let request = RequestContexts::capture();
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    let photon = photon_from_context()?;
    let backend = uf_product::access::use_resource_access_backend();
    let owned = owned_subscriptions(&ctx, backend.as_ref()).await;
    let subs = photon_backend::ops::list_subscriptions_owned_first_at(
        &photon,
        chrono::Utc::now(),
        stall_after,
        &owned,
    )
    .await
    .map_err(|e| map_ops_err(&e))?;
    let mut checked = Vec::with_capacity(subs.len());
    for sub in subs {
        let resource = crate::permissions::subscription_ref(&sub.subscription_id);
        request.restore();
        let access = reader_access(&request, backend.as_ref(), &resource, true).await;
        let sub = if access == crate::permissions::NO_ACCESS {
            redact_subscription(sub)
        } else {
            sub
        };
        checked.push((sub, access, resource));
    }
    // Owner lookups start together, so each reads the session while the restored contexts
    // are still there.
    request.restore();
    let owners = futures::future::join_all(
        checked
            .iter()
            .map(|(_, _, resource)| resource_owners(backend.as_ref(), resource)),
    )
    .await;
    Ok(checked
        .into_iter()
        .zip(owners)
        .map(|((sub, access, _), owner_rows)| {
            let yours = owned.contains(&sub.subscription_id);
            subscription_row(sub, access, &owner_rows, yours)
        })
        .collect())
}

/// Get a single subscription by ID, with the reader's role and its owners. Needs View on
/// the subscription.
///
/// An unknown id returns `None` before the check, as for [`get_topic`].
#[uf_product_macros::server]
pub async fn get_subscription(
    /// Unique identifier of the subscription to look up.
    id: String,
) -> Result<Option<SubscriptionRow>, ServerFnError> {
    let stall_after = stall_after();
    let request = RequestContexts::capture();
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    let photon = photon_from_context()?;
    photon_backend::validate_subscription_id(&id)
        .map_err(|e| ServerFnError::new(format!("get subscription: {e}")))?;
    let Some(sub) =
        photon_backend::ops::load_subscription_at(&photon, &id, chrono::Utc::now(), stall_after)
            .await
            .map_err(|e| map_ops_err(&e))?
    else {
        return Ok(None);
    };
    require_subscription(&id, "View").await?;
    let backend = uf_product::access::use_resource_access_backend();
    let resource = crate::permissions::subscription_ref(&id);
    let access = reader_access(&request, backend.as_ref(), &resource, true).await;
    request.restore();
    let owner_rows = resource_owners(backend.as_ref(), &resource).await;
    request.restore();
    let yours = owned_subscriptions(&ctx, backend.as_ref())
        .await
        .contains(&sub.subscription_id);
    Ok(Some(subscription_row(sub, access, &owner_rows, yours)))
}

/// The events a subscription still owes, oldest first, with the total waiting. Needs View
/// on the subscription.
#[uf_product_macros::server]
pub async fn get_waiting_events(
    /// Subscription id.
    subscription_id: String,
    /// Most events to return (capped at [`photon_backend::MAX_EVENT_LIST_LIMIT`]).
    limit: u32,
) -> Result<WaitingEvents, ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    let photon = photon_from_context()?;
    photon_backend::validate_subscription_id(&subscription_id)
        .map_err(|e| ServerFnError::new(format!("get waiting events: {e}")))?;
    require_subscription(&subscription_id, "View").await?;
    photon_backend::ops::load_waiting_events(&photon, &subscription_id, limit)
        .await
        .map_err(|e| map_ops_err(&e))
}

/// Pause a subscription: Photon stops dispatching to it until someone resumes it. Needs
/// Edit on the subscription. Fails with [`crate::errors::stale_error`] when it is already
/// paused.
#[uf_product_macros::server]
pub async fn pause_subscription(
    /// Subscription id.
    subscription_id: String,
) -> Result<(), ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    let by = actor_label(&ctx).await?;
    let photon = photon_from_context()?;
    let sub = action_target(&photon, &subscription_id, "pause").await?;
    require_subscription(&subscription_id, "Edit").await?;
    if let Some(paused) = &sub.paused {
        return Err(crate::errors::stale_error(
            "paused",
            &sub.subscription_name,
            &paused.by,
        ));
    }
    photon_backend::ops::pause_subscription(&photon, &subscription_id, &by)
        .await
        .map_err(|e| map_ops_err(&e))
}

/// Resume a paused subscription from its checkpoint. Needs Edit on the subscription. Fails
/// with [`crate::errors::stale_error`] when it is already running.
#[uf_product_macros::server]
pub async fn resume_subscription(
    /// Subscription id.
    subscription_id: String,
) -> Result<(), ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    let by = actor_label(&ctx).await?;
    let photon = photon_from_context()?;
    let sub = action_target(&photon, &subscription_id, "resume").await?;
    require_subscription(&subscription_id, "Edit").await?;
    if sub.paused.is_none() && sub.enabled {
        return Err(crate::errors::stale_error(
            "resumed",
            &sub.subscription_name,
            "Someone",
        ));
    }
    photon_backend::ops::resume_subscription(&photon, &subscription_id, &by)
        .await
        .map_err(|e| map_ops_err(&e))
}

/// Move a subscription's checkpoint to the newest event, dropping what waits; returns how
/// many events were skipped. Needs Edit on the subscription.
#[uf_product_macros::server]
pub async fn skip_subscription_to_latest(
    /// Subscription id.
    subscription_id: String,
) -> Result<u64, ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    let by = actor_label(&ctx).await?;
    let photon = photon_from_context()?;
    action_target(&photon, &subscription_id, "skip").await?;
    require_subscription(&subscription_id, "Edit").await?;
    photon_backend::ops::skip_subscription_to_latest(&photon, &subscription_id, &by)
        .await
        .map_err(|e| map_ops_err(&e))
}

/// What a replay from `from_kind`/`from_value` would resend, without moving anything.
/// Needs Run on the subscription.
///
/// `from_kind` is `seq` (start after that sequence number), `time` (RFC 3339) or `event`.
#[uf_product_macros::server]
pub async fn replay_preview(
    /// Subscription id.
    subscription_id: String,
    /// `seq`, `time` or `event`.
    from_kind: String,
    /// The sequence number, RFC 3339 time or event id.
    from_value: String,
) -> Result<ReplayPreviewSummary, ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    let photon = photon_from_context()?;
    let point = replay_point(&from_kind, &from_value).map_err(ServerFnError::new)?;
    action_target(&photon, &subscription_id, "replay").await?;
    require_subscription(&subscription_id, "Run").await?;
    photon_backend::ops::replay_preview(&photon, &subscription_id, &point)
        .await
        .map_err(|e| map_ops_err(&e))
}

/// Replay a subscription from a point: its checkpoint moves back and it handles those
/// events again. Needs Run on the subscription.
#[uf_product_macros::server]
pub async fn replay_subscription(
    /// Subscription id.
    subscription_id: String,
    /// `seq`, `time` or `event`.
    from_kind: String,
    /// The sequence number, RFC 3339 time or event id.
    from_value: String,
) -> Result<ReplayPreviewSummary, ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    let by = actor_label(&ctx).await?;
    let photon = photon_from_context()?;
    let point = replay_point(&from_kind, &from_value).map_err(ServerFnError::new)?;
    action_target(&photon, &subscription_id, "replay").await?;
    require_subscription(&subscription_id, "Run").await?;
    photon_backend::ops::replay_subscription(&photon, &subscription_id, &point, &by)
        .await
        .map_err(|e| map_ops_err(&e))
}

/// Retry the failing event now instead of waiting for its backoff. Needs Run on the
/// subscription.
#[uf_product_macros::server]
pub async fn retry_subscription_now(
    /// Subscription id.
    subscription_id: String,
) -> Result<(), ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    let by = actor_label(&ctx).await?;
    let photon = photon_from_context()?;
    action_target(&photon, &subscription_id, "retry").await?;
    require_subscription(&subscription_id, "Run").await?;
    photon_backend::ops::retry_subscription_now(&photon, &subscription_id, &by)
        .map_err(|e| map_ops_err(&e))
}

/// The subscription's dead-lettered deliveries, newest first. Needs View on the
/// subscription.
///
/// The dead-letter queue is in memory on the node that answers.
#[uf_product_macros::server]
pub async fn get_dead_letters(
    /// Subscription id.
    subscription_id: String,
    /// Most rows to return (capped at [`photon_backend::MAX_EVENT_LIST_LIMIT`]).
    limit: u32,
) -> Result<Vec<DeadLetter>, ServerFnError> {
    // Read context before the first await: during SSR this runs beside the page's other
    // reads and can lose it later.
    let request = RequestContexts::capture();
    let photon = photon_from_context()?;
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    photon_backend::validate_subscription_id(&subscription_id)
        .map_err(|e| ServerFnError::new(format!("get dead letters: {e}")))?;
    request.restore();
    require_subscription(&subscription_id, "View").await?;
    photon_backend::ops::load_dead_letters(&photon, &subscription_id, limit)
        .await
        .map_err(|e| map_ops_err(&e))
}

/// Publish a test event on a topic as the session actor; returns its id. Needs Run on the
/// topic.
///
/// `payload` is JSON text for an object (up to [`photon_backend::MAX_TEST_PAYLOAD_BYTES`]);
/// a blank `topic_key` publishes without a key. Every subscription on the topic receives it.
#[uf_product_macros::server]
pub async fn publish_test_event(
    /// Topic name.
    topic_name: String,
    /// Optional partition key.
    topic_key: Option<String>,
    /// JSON object text.
    payload: String,
) -> Result<String, ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    let photon = photon_from_context()?;
    photon_backend::validate_topic_name(&topic_name)
        .map_err(|e| ServerFnError::new(format!("publish test event: {e}")))?;
    require_topic(&topic_name, "Run").await?;
    let actor_json = serde_json::to_value(ctx.actor())
        .map_err(|e| ServerFnError::new(format!("publish test event: actor: {e}")))?;
    photon_backend::ops::publish_test_event(
        &photon,
        &topic_name,
        topic_key.as_deref(),
        &payload,
        actor_json,
    )
    .await
    .map_err(|e| map_ops_err(&e))
}

/// Get events (recent across all topics, or optionally filter by topic).
///
/// Results are capped at [`photon_backend::MAX_EVENT_LIST_LIMIT`]. When `topic_name` is
/// set, the query is topic-scoped via Photon `list_events_by_topic` and needs View on the
/// topic; otherwise only events on topics the reader can View are returned.
#[uf_product_macros::server]
pub async fn get_events(
    /// Optional topic name to restrict results to; when omitted, events from all
    /// topics are considered (still capped).
    topic_name: Option<String>,
    /// Maximum number of events to return.
    limit: u32,
) -> Result<Vec<EventSummary>, ServerFnError> {
    // Read context before the first await: during SSR it can be gone later.
    let request = RequestContexts::capture();
    let backend = uf_product::access::use_resource_access_backend();
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    let photon = photon_from_context()?;
    if let Some(topic) = topic_name.as_deref() {
        photon_backend::validate_topic_name(topic)
            .map_err(|e| ServerFnError::new(format!("get events: {e}")))?;
        require_topic(topic, "View").await?;
        return photon_backend::ops::load_events(&photon, Some(topic), limit)
            .await
            .map_err(|e| map_ops_err(&e));
    }
    let viewable = viewable_topics(&photon, &request, backend.as_ref()).await;
    let events = photon_backend::ops::load_events(&photon, None, limit)
        .await
        .map_err(|e| map_ops_err(&e))?;
    Ok(events
        .into_iter()
        .filter(|e| viewable.contains(&e.topic_name))
        .collect())
}

/// Get one page of the Events list: search by event id or key, a topic and a time range.
///
/// Searches only topics the reader can View; asking for one topic needs View on it. An
/// exact event id on a viewable topic comes back as `exact_id` (whatever the range or
/// topic filter) so the page can open it.
#[uf_product_macros::server]
pub async fn get_events_page(
    /// Filters, time range and page.
    query: EventsQuery,
) -> Result<EventsPage, ServerFnError> {
    // Read context before the first await: during SSR it can be gone later.
    let request = RequestContexts::capture();
    let backend = uf_product::access::use_resource_access_backend();
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    let photon = photon_from_context()?;
    if let Some(topic) = query
        .topic
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        photon_backend::validate_topic_name(topic)
            .map_err(|e| ServerFnError::new(format!("get events: {e}")))?;
        require_topic(topic, "View").await?;
    }
    let viewable: Vec<String> = viewable_topics(&photon, &request, backend.as_ref())
        .await
        .into_iter()
        .collect();
    photon_backend::ops::load_events_page(&photon, &query, &viewable, chrono::Utc::now())
        .await
        .map_err(|e| map_ops_err(&e))
}

/// Get a single event by ID, personal values masked. Needs View on the event's topic.
///
/// Each delivery row says whether the reader holds Edit on that subscription, so the page
/// offers Redeliver only where it would work.
#[uf_product_macros::server]
pub async fn get_event(
    /// Unique identifier of the event to look up.
    id: String,
) -> Result<Option<EventDetail>, ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    let photon = photon_from_context()?;
    let mut event = photon_backend::ops::load_event(&photon, &id)
        .await
        .map_err(|e| map_ops_err(&e))?;
    if let Some(event) = &mut event {
        require_topic(&event.topic_name, "View").await?;
        let backend = uf_product::access::use_resource_access_backend();
        for row in &mut event.deliveries {
            row.can_edit = reader_can(
                backend.as_ref(),
                &crate::permissions::subscription_ref(&row.subscription_id),
                "Edit",
            )
            .await;
        }
    }
    Ok(event)
}

/// Longest details text a reveal accepts.
pub const MAX_REVEAL_DETAILS_CHARS: usize = 500;

/// Show an event's personal fields to the reader, for this page view only.
///
/// Needs View on the event's topic and a reason. Records who asked, when, the reason and the
/// details in the topic's reveal log before returning anything.
#[uf_product_macros::server]
pub async fn reveal_event_fields(
    /// Event whose personal fields to show.
    event_id: String,
    /// Why the reader needs them.
    reason: RevealReason,
    /// What the reader typed to explain the reason.
    details: String,
) -> Result<RevealedFields, ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    let details = details.trim();
    if details.is_empty() {
        return Err(ServerFnError::new(
            "reveal personal fields: say why you need them",
        ));
    }
    if details.chars().count() > MAX_REVEAL_DETAILS_CHARS {
        return Err(ServerFnError::new(format!(
            "reveal personal fields: keep the details under {MAX_REVEAL_DETAILS_CHARS} characters"
        )));
    }
    let photon = photon_from_context()?;
    let topic = photon_backend::ops::event_topic(&photon, &event_id)
        .await
        .map_err(|e| map_ops_err(&e))?
        .ok_or_else(|| ServerFnError::new("reveal personal fields: no such event"))?;
    require_topic(&topic, "View").await?;
    let reveal = photon_backend::ops::reveal_event(&photon, &event_id)
        .await
        .map_err(|e| map_ops_err(&e))?
        .ok_or_else(|| {
            ServerFnError::new("reveal personal fields: this event's payload has expired")
        })?;
    let user_id = ctx
        .session_user_id()
        .cloned()
        .ok_or_else(|| ServerFnError::new("Authentication required"))?;
    let valence = ctx
        .valence()
        .map_err(|e| ServerFnError::new(format!("reveal personal fields: {e}")))?;
    let record = reveal_log::record(&valence, &topic, &event_id, &user_id, reason, details).await?;
    Ok(RevealedFields {
        fields: reveal.fields,
        payload_json: reveal.payload_json,
        published_by_id: reveal.published_by_id,
        record,
    })
}

/// A topic's reveal log, newest first. Needs Maintain on the topic (its owners).
#[uf_product_macros::server]
#[server(prefix = "/api", endpoint = "photon_reveal_log")]
pub async fn get_reveal_log(
    /// Topic whose reveal log to read.
    topic_name: String,
) -> Result<Vec<RevealRecordRow>, ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    photon_backend::validate_topic_name(&topic_name)
        .map_err(|e| ServerFnError::new(format!("get reveal log: {e}")))?;
    require_topic(&topic_name, "Maintain").await?;
    let valence = ctx
        .valence()
        .map_err(|e| ServerFnError::new(format!("get reveal log: {e}")))?;
    reveal_log::list(&valence, &topic_name).await
}

/// Send one event to one subscription again. Needs Edit on the subscription.
///
/// Only that subscription gets the event; its handler runs once more, so it may act twice.
#[uf_product_macros::server]
pub async fn redeliver_event(
    /// Event to send again.
    event_id: String,
    /// Subscription (`{topic}:{handler}`) to send it to.
    subscription_id: String,
) -> Result<(), ServerFnError> {
    let ctx = higgs::Higgs::from_request().await?;
    require_session(&ctx)?;
    photon_backend::validate_subscription_id(&subscription_id)
        .map_err(|e| ServerFnError::new(format!("redeliver: {e}")))?;
    require_subscription(&subscription_id, "Edit").await?;
    let photon = photon_from_context()?;
    let by = ctx
        .session_user_id()
        .map(|id| format!("user:{id}"))
        .ok_or_else(|| ServerFnError::new("Authentication required"))?;
    photon_backend::ops::redeliver_event(&photon, &event_id, &subscription_id, &by)
        .await
        .map_err(|e| map_ops_err(&e))
}

#[cfg(feature = "ssr")]
pub use reveal_log::{TopicOwnerRead, PHOTON_REVEALED_BY_VIEWER, PHOTON_TOPIC_OWNER_READ};

/// The per-topic reveal log: the `PhotonEventReveal` Valence model's privacy rules, writes
/// and reads.
#[cfg(feature = "ssr")]
mod reveal_log {
    use std::any::Any;

    use gauge::resource_permissions::{permission_name, ResourceAction};
    use leptos::prelude::ServerFnError;
    use valence::{
        Actor, ActorContext, Error, PolicyEvaluator, PrivacyOperation, PrivacyRule, Valence,
    };

    use super::{RevealReason, RevealRecordRow};
    use crate::generated::{PhotonEventReveal, PhotonEventRevealReason};
    use valence::{Model, RecordId, SortDirection, StringPredicate};

    fn revealed_by_viewer(record: &serde_json::Value, viewer: &Actor) -> bool {
        valence::privacy_policies::owner::check_owner_by_field(record, viewer, "revealed_by")
    }

    /// The person a reveal record names: they write it as themselves and can read it.
    pub const PHOTON_REVEALED_BY_VIEWER: PrivacyRule = PrivacyRule {
        name: "photon::REVEALED_BY_VIEWER",
        description: Some("The person who was shown the personal fields"),
        check: revealed_by_viewer,
    };

    /// Lets people with Maintain on the record's topic read it (System always passes).
    #[derive(Debug, Clone)]
    pub struct TopicOwnerRead {
        /// Valence privacy rule name.
        pub rule_name: &'static str,
    }

    /// The topic's owners read its reveal log.
    pub const PHOTON_TOPIC_OWNER_READ: TopicOwnerRead = TopicOwnerRead {
        rule_name: "photon::TOPIC_OWNER_READ",
    };

    #[async_trait::async_trait]
    impl PolicyEvaluator for TopicOwnerRead {
        fn name(&self) -> &'static str {
            self.rule_name
        }

        fn description(&self) -> Option<&'static str> {
            Some("Maintain on the record's Photon topic")
        }

        async fn evaluate(
            &self,
            _op: PrivacyOperation,
            record: &serde_json::Value,
            actor: &dyn ActorContext,
            v: &Valence,
        ) -> valence::Result<bool> {
            let viewer: Actor = serde_json::from_value(actor.actor_json().clone())
                .map_err(|e| Error::Internal(format!("invalid actor context: {e}")))?;
            if viewer.is_system() {
                return Ok(true);
            }
            let Some(topic) = record.get("topic_name").and_then(serde_json::Value::as_str) else {
                return Ok(false);
            };
            let name = permission_name(
                crate::permissions::PHOTON_TOPIC,
                topic,
                ResourceAction::Maintain,
            );
            gauge::service::actor_can(v, &name)
                .await
                .map_err(|e| Error::Privacy(format!("topic owner check for '{name}': {e}")))
        }

        fn as_any(&self) -> &dyn Any {
            self
        }
    }

    fn reveal_err(e: impl std::fmt::Display) -> ServerFnError {
        ServerFnError::new(format!("reveal log: {e}"))
    }

    const fn stored_reason(reason: RevealReason) -> PhotonEventRevealReason {
        match reason {
            RevealReason::Support => PhotonEventRevealReason::Support,
            RevealReason::Debugging => PhotonEventRevealReason::Debugging,
            RevealReason::DataSubjectRequest => PhotonEventRevealReason::DataSubjectRequest,
        }
    }

    fn row(model: &PhotonEventReveal) -> RevealRecordRow {
        RevealRecordRow {
            event_id: model.event_id().clone(),
            revealed_by: model.revealed_by().map(|r| r.id().to_string()),
            revealed_at: model.revealed_at().to_rfc3339(),
            reason: RevealReason::parse(model.reason().as_str()).unwrap_or(RevealReason::Support),
            details: model.details().clone(),
        }
    }

    /// Write one reveal as the session actor and return it as the log shows it.
    pub async fn record(
        valence: &Valence,
        topic: &str,
        event_id: &str,
        user_id: &str,
        reason: RevealReason,
        details: &str,
    ) -> Result<RevealRecordRow, ServerFnError> {
        let model = PhotonEventReveal::new(
            topic.to_string(),
            event_id.to_string(),
            Some(RecordId::new(
                "user",
                user_id.strip_prefix("user:").unwrap_or(user_id),
            )),
            chrono::Utc::now(),
            stored_reason(reason),
            details.to_string(),
        )
        .map_err(reveal_err)?;
        let saved = PhotonEventReveal::create(model, valence, valence::use_!(r"When someone on the Photon admin app asks to see an event's **personal fields**, we first **save a reveal record**: the event and its topic, **who asked**, the time, the **reason** they picked and the **details** they typed. Only after the record is saved are the fields shown to that person, on that page. The person who asked and the **owners of the topic** can read the record in the topic's reveal log, and nobody can change or delete it."))
            .await
            .map_err(reveal_err)?;
        Ok(row(&saved))
    }

    /// Every reveal on `topic` the actor may read, newest first.
    pub async fn list(
        valence: &Valence,
        topic: &str,
    ) -> Result<Vec<RevealRecordRow>, ServerFnError> {
        let rows = PhotonEventReveal::query(valence, valence::use_!(r"To show a topic's **reveal log** to the **owners of the topic** on the Photon admin app, we **list its reveal records**: which event, **who was shown its personal fields**, when, and the **reason and details** they gave. The records are returned newest first to the owner who asked for the log."))
            .where_topic_name(StringPredicate::Equals(topic.to_string()))
            .order_by_revealed_at(SortDirection::Desc)
            .await
            .map_err(reveal_err)?;
        Ok(rows.iter().map(row).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_prefers_a_trimmed_display_name() {
        assert_eq!(label_for("kenji", Some("  Kenji Mori ")), "Kenji Mori");
        assert_eq!(label_for("kenji", Some("   ")), "kenji");
        assert_eq!(label_for("kenji", None), "kenji");
    }

    #[test]
    fn redacted_topic_keeps_only_the_name() {
        let topic = TopicSummary {
            topic_name: "orders.created".into(),
            keyed_by: Some("order_id".into()),
            schema_json: "{}".into(),
            event_count_24h: 12,
            subscription_count: 3,
            worst_health: Some(SubscriptionHealth::Stalled),
            last_event_at: None,
        };
        let redacted = redact_topic(topic);
        assert_eq!(redacted.topic_name, "orders.created");
        assert_eq!(redacted.keyed_by, None);
        assert_eq!(redacted.schema_json, "");
        assert_eq!(
            (redacted.event_count_24h, redacted.subscription_count),
            (0, 0)
        );
        assert_eq!(redacted.worst_health, None);
    }

    #[test]
    fn redacted_subscription_keeps_id_name_and_topic() {
        let sub = SubscriptionSummary {
            subscription_id: "orders.created:billing".into(),
            subscription_name: "billing".into(),
            topic_name: "orders.created".into(),
            enabled: true,
            mode: "durable".into(),
            topic_key_filter: Some("eu".into()),
            checkpoint_lag: 7,
            last_seq: Some(40),
            last_processed_at: Some("2026-11-25T00:00:00Z".into()),
            health: SubscriptionHealth::Failing,
            waiting: 7,
            failures_24h: 3,
            last_error: Some("smtp refused".into()),
            ..SubscriptionSummary::default()
        };
        let redacted = redact_subscription(sub);
        assert_eq!(redacted.subscription_id, "orders.created:billing");
        assert_eq!(redacted.subscription_name, "billing");
        assert_eq!(redacted.topic_name, "orders.created");
        assert!(!redacted.enabled);
        assert_eq!(redacted.mode, "");
        assert_eq!(redacted.topic_key_filter, None);
        assert_eq!((redacted.checkpoint_lag, redacted.last_seq), (0, None));
        assert_eq!(redacted.last_processed_at, None);
        assert_eq!(redacted.health, SubscriptionHealth::NotStarted);
        assert_eq!((redacted.waiting, redacted.failures_24h), (0, 0));
        assert_eq!(redacted.last_error, None);
    }

    #[test]
    fn owner_prefers_a_team_over_the_admin_group() {
        assert_eq!(owner_label(&[]), crate::permissions::DEFAULT_OWNER_LABEL);
        assert_eq!(
            owner_label(&[("Photon admins".into(), true), ("Warehouse".into(), false)]),
            "Warehouse"
        );
        assert_eq!(owner_label(&[("Admins".into(), true)]), "Admins");
    }

    #[test]
    fn partial_line_counts_what_the_reader_sees() {
        let summary = |subs_seen, topics_seen| DashboardSummary {
            stats: DashboardStats {
                topic_count: 4,
                subscription_count: 6,
                event_count_24h: 0,
                need_attention: 0,
            },
            topics_in_full: topics_seen,
            subscriptions_in_full: subs_seen,
        };
        assert_eq!(
            summary(0, 0).partial_line().as_deref(),
            Some("You can see 0 of 6 subscriptions and 0 of 4 topics in full.")
        );
        assert_eq!(summary(6, 4).partial_line(), None);
    }

    #[test]
    fn roles_decide_actions() {
        let row = |access: &str| SubscriptionRow {
            sub: SubscriptionSummary::default(),
            access: access.into(),
            owner: String::new(),
            owners: vec![],
            yours: false,
        };
        assert!(row("Owner").can_edit() && row("Owner").can_run());
        assert!(row("Can edit").can_edit() && row("Can edit").can_run());
        assert!(!row("Can run").can_edit() && row("Can run").can_run());
        assert!(!row("Can view").can_edit() && !row("Can view").can_run());
    }

    #[test]
    fn replay_points_parse() {
        assert_eq!(
            replay_point("seq", " 40 "),
            Ok(photon_backend::ReplayPoint::AfterSeq(40))
        );
        assert!(replay_point("seq", "forty").is_err());
        assert_eq!(
            replay_point("event", "ev-1"),
            Ok(photon_backend::ReplayPoint::Event("ev-1".into()))
        );
        assert!(replay_point("bogus", "1").is_err());
    }

    #[test]
    fn rows_report_access() {
        let row = TopicRow {
            topic: redact_topic(TopicSummary {
                topic_name: "t".into(),
                keyed_by: None,
                schema_json: String::new(),
                event_count_24h: 0,
                subscription_count: 0,
                worst_health: None,
                last_event_at: None,
            }),
            access: crate::permissions::NO_ACCESS.into(),
            owner: crate::permissions::DEFAULT_OWNER_LABEL.into(),
        };
        assert!(!row.has_access());
        assert!(TopicRow {
            access: "Can view".into(),
            ..row
        }
        .has_access());
    }
}
