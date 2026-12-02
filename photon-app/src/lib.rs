#![recursion_limit = "256"]
//! Photon operations app — inspect Photon topics, subscriptions, and event streams.
//!
//! Leptos UI mounted under `/photon` so operators can see what Photon is doing at
//! runtime without building custom pages. Registers alongside other product apps via
//! `uf_app!` and requires an authenticated session before server functions load registry or
//! event data. Each topic and subscription has its own access (View, Run, Edit, Maintain);
//! see [`permissions`].
//!
//! Orbital inventory macros (`uf_app!`, `orbital_routes_extract`) emit undocumented
//! associated items, so this crate allows `missing_docs` at the crate root while keeping
//! hand-written modules and items documented.
//!
//! ## Features
//!
//! - **Photon admin routes** — Provides the nested `/photon` route tree behind auth for
//!   dashboard, topics, subscriptions, and events. Mount once when the host router starts.
//!   [Get started](#mount-photon-routes)
//! - **Dashboard KPIs** — Shows topic, subscription, and 24-hour event counters on
//!   [`PhotonDashboardPage`] via [`get_dashboard_stats`] plus a recent-events preview
//!   table from [`get_recent_events`]. [Get started](#dashboard-kpis)
//! - **Topics browser** — Lists registry topics and opens detail pages via [`get_topics`]
//!   and [`get_topic`]. [Get started](#browse-topics)
//! - **Subscriptions browser** — Lists delivery handlers and opens detail pages via
//!   [`get_subscriptions`] and [`get_subscription`].
//!   [Get started](#browse-subscriptions)
//! - **Events browser** — Searches events by id or key, topic and time with a total, and
//!   opens an event page that says who handled it, via [`get_events_page`] and
//!   [`get_event`]. Personal fields stay masked until [`reveal_event_fields`] records a
//!   reason. [Get started](#browse-events)
//! - **Server function wrappers** — Exposes [`mod@server`] Higgs `#[server]` fns and DTO
//!   re-exports backed by [`photon_backend`] pure mapping helpers.
//!
//! ## Mount Photon routes
//!
//! [`PhotonRoutes`] nests the full `/photon` subtree inside a host Leptos `<Routes>` tree.
//! Operators see Photon registry topics, delivery subscriptions and stored events, and can
//! send one event to one subscription again. Mount during host router setup at startup, alongside other `uf_app!`
//! product routes — the macro registers launcher metadata and the `/photon` inventory entry.
//!
//! **Prerequisites:** `ssr` on this crate; authenticated session; a
//! `uf_product::access::ResourceAccessBackend` in Leptos request context (without one every
//! per-resource check fails closed); bundles made at boot with
//! `permissions::ensure_photon_resource_bundles`, owned by the group that holds
//! [`PHOTON_ADMIN_PERMISSION`]; `Arc<photon::Photon>` in Leptos request context for IO.
//!
//! ```rust,ignore
//! use leptos::prelude::*;
//! use leptos_router::components::Routes;
//! use photon_app::PhotonRoutes;
//!
//! view! {
//!     <Routes fallback=|| "not found">
//!         <PhotonRoutes />
//!     </Routes>
//! }
//! ```
//!
//! On success `/photon` resolves to the dashboard, `/photon/topics` lists registry topics,
//! and nested detail routes load topic, subscription, and event pages. Unauthenticated
//! sessions are rejected by server functions — see root `SECURITY.md`.
//!
//! ## Dashboard KPIs
//!
//! The dashboard answers how large the Photon footprint is right now: topic count,
//! subscription count, and 24-hour event volume. [`PhotonDashboardPage`] calls
//! [`get_dashboard_stats`] on each SSR render and [`get_recent_events`] for the preview
//! table — use this landing page after mounting routes when operators need a quick health
//! snapshot.
//!
//! **Prerequisites:** [`PhotonRoutes`] mounted; `ssr` feature; `PhotonAdmin` permission;
//! Photon request context wired.
//!
//! ```rust,ignore
//! use photon_app::{
//!     PhotonDashboardPage, get_dashboard_stats, get_recent_events, DashboardSummary,
//! };
//!
//! // PhotonDashboardPage calls these on each SSR render:
//! let summary: DashboardSummary = get_dashboard_stats().await?;
//! assert_eq!(summary.stats.topic_count, 3);
//! assert_eq!(summary.stats.event_count_24h, 12);
//! assert!(summary.topics_in_full <= summary.stats.topic_count);
//!
//! let recent = get_recent_events(20).await?;
//! assert!(recent.len() <= 20);
//! ```
//!
//! On success `summary.stats` carries `topic_count`, `subscription_count`, and
//! `event_count_24h`, and `topics_in_full` / `subscriptions_in_full` count what the reader can
//! View (the page says "You can see 0 of 6 subscriptions…" when that's not everything);
//! `recent` holds preview rows for the dashboard table. Blank or unsafe path ids are
//! rejected by `photon_backend::validate_*` before Photon IO.
//!
//! ## Browse topics
//!
//! Topic pages list registry schemas, per-topic counts, owners and the worst health among each
//! topic's subscribers. [`PhotonTopicsIndexPage`]
//! loads [`get_topics`] for the index; [`PhotonTopicDetailPage`] calls [`get_topic`] and
//! filtered subscriptions and events for one topic name. Open these routes when operators
//! need schema JSON or a single-topic drill-down.
//!
//! **Prerequisites:** Routes mounted; topic names must pass `photon_backend::validate_topic_name`.
//!
//! ```rust,ignore
//! use photon_app::{
//!     PhotonTopicsIndexPage, get_topics, get_topic, TopicRow,
//! };
//!
//! // PhotonTopicsIndexPage loads get_topics for the index, with the reader's role per row:
//! let topics: Vec<TopicRow> = get_topics().await?;
//! assert_eq!(topics.first().map(|t| t.topic.topic_name.as_str()), Some("orders"));
//! assert_eq!(topics.first().map(|t| t.access.as_str()), Some("Can view"));
//!
//! let detail = get_topic("orders".into()).await?.expect("orders is registered");
//! assert_eq!(detail.topic.topic_name, "orders");
//! ```
//!
//! On success the index returns sorted [`TopicRow`]s (topics the reader holds nothing on carry
//! only their name and "No access") and detail resolves one topic when the reader has View on
//! it, or fails with a permission-denied error. A name Photon doesn't know returns `Ok(None)`,
//! and the page shows "No topic called …" with Back to Topics. Oversized or path-unsafe names
//! fail validation before registry lookup.
//!
//! ## Browse subscriptions
//!
//! Subscription pages show each handler's health in words (Healthy, Catching up, Stalled,
//! Failing, Paused, Not started), how many events wait and how long, and when it last handled
//! one. [`PhotonSubscriptionsIndexPage`] loads [`get_subscriptions`], sorted worst first;
//! [`PhotonSubscriptionDetailPage`] calls [`get_subscription`] and [`get_waiting_events`] for
//! one handler id and offers [`pause_subscription`], [`resume_subscription`],
//! [`replay_subscription`], [`retry_subscription_now`] and [`skip_subscription_to_latest`] to
//! readers whose role allows them. Hosts can set the Stalled threshold with [`StallAfter`].
//!
//! **Prerequisites:** Routes mounted; subscription ids must pass
//! `photon_backend::validate_subscription_id`.
//!
//! ```rust,ignore
//! use photon_app::{
//!     PhotonSubscriptionsIndexPage, get_subscriptions, get_subscription,
//!     SubscriptionRow,
//! };
//!
//! // PhotonSubscriptionsIndexPage loads get_subscriptions, with the reader's role per row:
//! let subs: Vec<SubscriptionRow> = get_subscriptions().await?;
//! assert_eq!(subs.first().map(|s| s.sub.subscription_id.as_str()), Some("reg.key"));
//!
//! let detail = get_subscription("reg.key".into()).await?;
//! assert_eq!(detail.map(|row| row.sub.subscription_id).as_deref(), Some("reg.key"));
//! ```
//!
//! On success the index lists [`SubscriptionRow`]s from the admin snapshot and detail resolves
//! one handler when the reader has View on it, or fails with a permission-denied error. An id
//! Photon doesn't know returns `Ok(None)`, and the page shows "No subscription called …" with
//! Back to Subscriptions. Blank or slash-containing ids are rejected before lookup.
//!
//! ## Browse events
//!
//! [`PhotonEventsIndexPage`] searches events 25 at a time with [`get_events_page`]: an exact
//! event id opens that event, anything else matches keys exactly, within a topic and a time
//! range. [`PhotonEventDetailPage`] calls [`get_event`] for one id and shows each
//! subscription as Handled, Waiting or Failed. Open these routes when operators trace an
//! event or check who handled it.
//!
//! **Prerequisites:** Routes mounted; event ids must pass `photon_backend::validate_event_id`.
//! The host registers the `photon_event_reveal` Valence model (it ships in [`generated`]).
//!
//! ```rust,ignore
//! use photon_app::{get_event, get_events_page, EventDetail, EventsQuery};
//!
//! let page = get_events_page(EventsQuery { q: Some("ord-318".into()), page: 1, ..Default::default() }).await?;
//! assert!(page.rows.len() <= 25);
//!
//! let detail: Option<EventDetail> = get_event("ev-1".into()).await?;
//! ```
//!
//! Event details come back with personal fields masked. [`reveal_event_fields`] returns the
//! real values after View on the topic and a reason, and records the reveal in the topic's
//! reveal log ([`get_reveal_log`], owners only). An event whose payload has expired keeps its
//! metadata (`transport_expired`) when the dead-letter queue still knows it; an unknown id
//! returns `Ok(None)`, and the page says so with Search events. [`redeliver_event`] sends one event to one subscription again.
//!
//! ## Feature flags
//!
//! | Flag | Effect |
//! |------|--------|
//! | `ssr` | Server-side Leptos split; required for `#[server]` fns and Photon IO. |
//! | `hydrate` | Client-side hydration for routed pages and Orbital shell components. |
//!
//! ## Routes
//!
//! Mounted under `/photon` by [`PhotonRoutes`]. Topic and
//! subscription pages have an Access tab with the shared Access card.
//!
//! | Path | Page | Key server fn(s) |
//! |---|---|---|
//! | `/photon` | [`PhotonDashboardPage`] | [`get_dashboard_stats`], [`get_recent_events`] |
//! | `/photon/topics` | [`PhotonTopicsIndexPage`] | [`get_topics`] |
//! | `/photon/topics/:topic_name` | [`PhotonTopicDetailPage`] | [`get_topic`], [`get_subscriptions`], [`get_events`] |
//! | `/photon/subscriptions` | [`PhotonSubscriptionsIndexPage`] | [`get_subscriptions`] |
//! | `/photon/subscriptions/:id` | [`PhotonSubscriptionDetailPage`] | [`get_subscription`], [`get_events`] |
//! | `/photon/events` | [`PhotonEventsIndexPage`] | [`get_events_page`], [`get_topics`] |
//! | `/photon/events/:id` | [`PhotonEventDetailPage`] | [`get_event`], [`reveal_event_fields`], [`redeliver_event`] |
//!
//! ## Examples
//!
//! Start with [Mount Photon routes](#mount-photon-routes). The `photon-backend` unit and integ
//! suites in `docs/VERIFICATION.md` cover server-fn contracts. Runnable host:
//! `examples/protected-photon-host` (auth + dashboard KPIs; inventory `photon` / `/photon`).
//!
//! ## Where to look next
//!
//! - [`PhotonLayout`] — shared app bar / nav shell wrapping every route.
//! - [`mod@server`] — server functions and DTOs backing the UI.
//! - [`permissions`] — the `PhotonAdmin` manifest and the topic and subscription resource kinds.
//! - `photon_backend` — id validation and pure mapping helpers used by these server fns.

#![allow(missing_docs)]
// Orbital / Leptos macros leave cfg-gated items that look unused under `ssr` alone;
// keep the allow narrow to unknown_lints (workspace also allows unknown_lints).
#![cfg_attr(feature = "ssr", allow(unknown_lints))]

use leptos::prelude::*;
use leptos_router::{
    components::{ParentRoute, Route},
    path, Lazy,
};
use uf_product_macros::uf_app;

mod components;
/// Server errors as a title and a sentence for the screen.
pub mod errors;
mod hydration;
mod layout;
mod lazy_routes;
/// Page components for the Photon ops UI.
pub mod pages;
/// Permission manifest and per-topic / per-subscription resource kinds.
pub mod permissions;
/// SSR server functions and DTOs backing the Photon ops UI.
pub mod server;

/// Build-generated Valence models (the reveal log; its rules live in [`mod@server`]).
#[cfg(feature = "ssr")]
#[allow(
    dead_code,
    unused_imports,
    missing_docs,
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::restriction
)]
pub mod generated {
    use crate::server::{PHOTON_REVEALED_BY_VIEWER, PHOTON_TOPIC_OWNER_READ};
    use valence::privacy_policies::common::BLOCK_ALL;

    include!(concat!(env!("OUT_DIR"), "/generated_models.rs"));
}

pub use layout::PhotonLayout;
pub use lazy_routes::{
    prefetch_family, PhotonDashboardRoute, PhotonEventDetailRoute, PhotonEventsIndexRoute,
    PhotonLayoutRouteView, PhotonSubscriptionDetailRoute, PhotonSubscriptionsIndexRoute,
    PhotonTopicDetailRoute, PhotonTopicsIndexRoute,
};
pub use pages::{
    PhotonDashboardPage, PhotonEventDetailPage, PhotonEventsIndexPage,
    PhotonSubscriptionDetailPage, PhotonSubscriptionsIndexPage, PhotonTopicDetailPage,
    PhotonTopicsIndexPage,
};
pub use server::{
    get_dashboard_stats, get_event, get_events, get_events_page, get_recent_events, get_reveal_log,
    get_subscription, get_subscriptions, get_topic, get_topics, get_waiting_events,
    pause_subscription, redeliver_event, replay_preview, replay_subscription, resume_subscription,
    retry_subscription_now, reveal_event_fields, skip_subscription_to_latest, DashboardStats,
    DashboardSummary, EventDetail, EventSummary, EventsPage, EventsQuery, StallAfter,
    SubscriptionRow, SubscriptionSummary, TopicRow, TopicSummary, PHOTON_ADMIN_PERMISSION,
};

uf_app! {
    name: "Photon",
    id: "photon",
    description: "Event pipeline management",
    icon: "💫",
    version: "0.1.0",
    routes: PhotonRoutes,
    route_path: "/photon",
    repository: "https://github.com/unified-field-dev/photon-uf-app",
    permission_manifest: permissions::PhotonPermission,
}

/// Photon's nested route tree, gated behind an auth guard and mounted at `/photon`.
///
/// Leaf pages are [`LazyRoute`](leptos_router::LazyRoute) views so
/// `cargo leptos --split` can emit a separate WASM chunk for this family.
/// Registers dashboard, topic, subscription, and event index/detail routes. Intended to be
/// used inside a host `<Routes>` component, e.g. `<PhotonRoutes />`.
#[orbital_macros::orbital_routes_extract]
#[component(transparent)]
pub fn PhotonRoutes() -> impl leptos_router::MatchNestedRoutes + Clone {
    view! {
        <ParentRoute path=path!("photon") view=PhotonLayoutRouteView>
            <Route path=path!("") view={Lazy::<PhotonDashboardRoute>::new()} />
            <Route path=path!("topics") view={Lazy::<PhotonTopicsIndexRoute>::new()} />
            <Route path=path!("topics/:topic_name") view={Lazy::<PhotonTopicDetailRoute>::new()} />
            <Route path=path!("subscriptions") view={Lazy::<PhotonSubscriptionsIndexRoute>::new()} />
            <Route path=path!("subscriptions/:id") view={Lazy::<PhotonSubscriptionDetailRoute>::new()} />
            <Route path=path!("events") view={Lazy::<PhotonEventsIndexRoute>::new()} />
            <Route path=path!("events/:id") view={Lazy::<PhotonEventDetailRoute>::new()} />
        </ParentRoute>
    }
    .into_inner()
}
