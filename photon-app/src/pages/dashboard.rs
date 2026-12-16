use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use leptos_router::NavigateOptions;
use orbital::components::{
    Card, CardContent, CardHeader, CardHeaderAction, ContentContainer, EmptyState, SpacingSize,
    Subtitle2, Title3,
};
use orbital::primitives::{
    Button, ButtonAppearance, ButtonSize, Flex, Link, MessageBar, MessageBarIntent, Table,
    TableBody, TableCell, TableHeader, TableHeaderCell, TableRow, Timestamp,
};

use crate::components::{
    needs_attention_rows, server_fn_error_bar, NeedsAttentionTable, NeedsAttentionTableSkeleton,
    PhotonStatsGrid, StatsGridSkeleton, TableSkeleton,
};
use crate::server::{get_dashboard_stats, get_recent_events, get_subscriptions, EventSummary};

/// Rows the Recent events card shows.
const RECENT_EVENTS: u32 = 5;

/// Event, Topic, Key and Published for the newest events.
#[component]
fn RecentEventsTable(
    /// Newest first.
    events: Vec<EventSummary>,
) -> impl IntoView {
    if events.is_empty() {
        return view! { <EmptyState message="No events yet" /> }.into_any();
    }
    let (style_sheet, class_names) = turf::inline_style_sheet_values! {
        .Table { width: 100%; }
    };
    let body = events
        .into_iter()
        .map(|e| {
            let href = photon_backend::photon_event_path(&e.event_id);
            let topic_href = photon_backend::photon_topic_path(&e.topic_name);
            let published = e.created_at;
            view! {
                <TableRow attr:data-testid="photon-recent-event-row">
                    <TableCell><Link href=href>{e.event_id}</Link></TableCell>
                    <TableCell><Link href=topic_href>{e.topic_name}</Link></TableCell>
                    <TableCell>{e.topic_key.unwrap_or_else(|| "-".into())}</TableCell>
                    <TableCell><Timestamp value=published /></TableCell>
                </TableRow>
            }
        })
        .collect_view();
    view! {
        <style>{style_sheet}</style>
        <Table class=class_names.table>
            <TableHeader>
                <TableRow>
                    <TableHeaderCell>"Event"</TableHeaderCell>
                    <TableHeaderCell>"Topic"</TableHeaderCell>
                    <TableHeaderCell>"Key"</TableHeaderCell>
                    <TableHeaderCell>"Published"</TableHeaderCell>
                </TableRow>
            </TableHeader>
            <TableBody>{body}</TableBody>
        </Table>
    }
    .into_any()
}

#[component]
fn RecentEventsSkeleton() -> impl IntoView {
    view! {
        <TableSkeleton
            columns=vec![("Event", "96px"), ("Topic", "120px"), ("Key", "96px"), ("Published", "96px")]
            rows=RECENT_EVENTS as usize
        />
    }
}

/// A card with a heading, a button to the full list, and its content. The heading and the
/// button render at once; only `children` waits for data.
#[component]
fn DashboardCard(
    /// Card heading.
    title: &'static str,
    /// Button text.
    action: &'static str,
    /// Where the button goes.
    href: &'static str,
    /// `data-testid` on the card.
    testid: &'static str,
    children: Children,
) -> impl IntoView {
    let navigate = use_navigate();
    view! {
        <div data-testid=testid>
            <Card>
                <CardHeader>
                    <Subtitle2>{title}</Subtitle2>
                    <CardHeaderAction slot>
                        <Button
                            appearance=ButtonAppearance::Subtle
                            size=ButtonSize::Small
                            on_click=Callback::new(move |_| navigate(href, NavigateOptions::default()))
                        >
                            {action}
                        </Button>
                    </CardHeaderAction>
                </CardHeader>
                <CardContent>{children()}</CardContent>
            </Card>
        </div>
    }
}

/// Photon dashboard: what needs attention first, then the counts and the newest events.
#[component]
pub fn PhotonDashboardPage() -> impl IntoView {
    crate::hydration::forget_server_resources();
    let stats_res = Resource::new(|| (), |()| async move { get_dashboard_stats().await });
    let events_res = Resource::new(
        || (),
        |()| async move { get_recent_events(RECENT_EVENTS).await },
    );
    let subs_res = Resource::new(|| (), |()| async move { get_subscriptions().await });

    view! {
        <ContentContainer data_testid="photon-dashboard">
            <Flex vertical=true gap=SpacingSize::Size240.flex_gap()>
                <Title3>"Photon"</Title3>

                // Both the fallback and the content render a wrapper element: a boundary
                // that can render nothing at all fails to hydrate when the server streams it.
                <Suspense fallback=|| view! { <div></div> }>
                    <div>
                        {move || stats_res.get().and_then(Result::ok).and_then(|s| s.partial_line()).map(|line| view! {
                            <MessageBar intent=MessageBarIntent::Info attr:data-testid="photon-dashboard-partial">
                                {line}
                            </MessageBar>
                        })}
                    </div>
                </Suspense>

                <DashboardCard
                    title="Needs attention"
                    action="All subscriptions"
                    href=crate::paths::SUBSCRIPTIONS
                    testid="photon-needs-attention"
                >
                    <Suspense fallback=move || view! { <NeedsAttentionTableSkeleton /> }>
                        {move || match subs_res.get() {
                            Some(Ok(rows)) => {
                                let can_view_any = rows.iter().any(crate::server::SubscriptionRow::has_access);
                                view! {
                                    <NeedsAttentionTable rows=needs_attention_rows(rows) can_view_any=can_view_any />
                                }.into_any()
                            }
                            Some(Err(e)) => server_fn_error_bar(&e),
                            None => view! { <NeedsAttentionTableSkeleton /> }.into_any(),
                        }}
                    </Suspense>
                </DashboardCard>

                <Suspense fallback=move || view! { <StatsGridSkeleton /> }>
                    {move || match stats_res.get() {
                        Some(Ok(summary)) => view! {
                            <PhotonStatsGrid stats=summary.stats />
                        }.into_any(),
                        Some(Err(e)) => server_fn_error_bar(&e),
                        None => view! { <StatsGridSkeleton /> }.into_any(),
                    }}
                </Suspense>

                <DashboardCard
                    title="Recent events"
                    action="All events"
                    href=crate::paths::EVENTS
                    testid="photon-recent-events"
                >
                    <Suspense fallback=move || view! { <RecentEventsSkeleton /> }>
                        {move || match events_res.get() {
                            Some(Ok(events)) => view! {
                                <RecentEventsTable events=events />
                            }.into_any(),
                            Some(Err(e)) => server_fn_error_bar(&e),
                            None => view! { <RecentEventsSkeleton /> }.into_any(),
                        }}
                    </Suspense>
                </DashboardCard>
            </Flex>
        </ContentContainer>
    }
}
