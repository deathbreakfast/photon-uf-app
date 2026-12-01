// `#[component]` writes each prop name into its generated builder docs, where
// clippy's `doc_markdown` flags snake_case names. Backticks can't be added there.
#![allow(clippy::doc_markdown)]

use leptos::prelude::*;
use leptos_router::hooks::use_params_map;
use orbital::components::{
    Card, ContentContainer, SkeletonItemSize, SpacingSize, Subtitle2, Title3,
};
use orbital::primitives::{
    Button, ButtonAppearance, Flex, FlexGap, FlexWrap, Link, MessageBar, MessageBarBody,
    MessageBarIntent, MessageBarTitle,
};

use crate::components::{
    server_fn_error_bar, server_fn_error_or_denied, DeniedAction, EventsTable, EventsTableColumns,
    EventsTableSkeleton, LinesCardSkeleton, PublishTestDialog, ResourceTabs, TopicMetaCard,
    TopicSubscriptionsTable, TopicSubscriptionsTableSkeleton,
};
use crate::permissions::{denied_resource, topic_ref};
use crate::server::{get_events, get_subscriptions, get_topic, TopicRow};

/// Recent events columns: the topic is the page's, so no Topic or Key column.
const TOPIC_EVENT_COLUMNS: EventsTableColumns = EventsTableColumns {
    show_event_id: true,
    show_topic: false,
    show_key: false,
    show_seq: true,
    show_created: true,
};

/// Placeholder for `TopicMetaCard`: keyed-by, schema, and counts lines.
#[component]
fn TopicMetaSkeleton() -> impl IntoView {
    view! {
        <LinesCardSkeleton lines=vec![
            ("140px", SkeletonItemSize::S16),
            ("80%", SkeletonItemSize::S16),
            ("200px", SkeletonItemSize::S16),
        ] />
    }
}

/// Publish test event for readers with Run; disabled, with a way to ask, for readers who
/// can view the topic but lack Run; nothing otherwise.
#[component]
fn TopicActions(
    /// The topic with the reader's role.
    topic_res: Resource<Result<Option<TopicRow>, ServerFnError>>,
    /// The Publish dialog's open state.
    publish_open: RwSignal<bool>,
    /// Called with the new event's id.
    on_published: Callback<String>,
) -> impl IntoView {
    view! {
        <Transition fallback=|| ()>
            {move || match topic_res.get() {
                Some(Ok(Some(row))) if row.can_run() => view! {
                    <Button appearance=ButtonAppearance::Secondary attr:data-testid="photon-topic-action-publish" on_click=Callback::new(move |_| publish_open.set(true))>
                        "Publish test event"
                    </Button>
                    <PublishTestDialog open=publish_open topic_name=row.topic.topic_name on_published=on_published />
                }.into_any(),
                Some(Ok(Some(row))) if row.has_access() => view! {
                    <div data-testid="photon-topic-action-publish-denied">
                        <DeniedAction resource=topic_ref(&row.topic.topic_name) action="Run" label="Publish test event" />
                    </div>
                }.into_any(),
                _ => ().into_any(),
            }}
        </Transition>
    }
}

/// Detail view for a single topic: schema, subscriptions, and recent events, with an Access tab.
/// Readers with Run get Publish test event; readers who can view it but lack Run see the
/// button disabled, with a way to ask for access.
///
/// Without View on the topic, the schema and events give way to the shared denied state with
/// Request access; the title and the subscriptions list stay.
#[component]
pub fn PhotonTopicDetailPage() -> impl IntoView {
    crate::hydration::forget_server_resources();
    let params = use_params_map();
    let topic_name = move || params.get().get("topic_name").unwrap_or_default();

    let topic_res = Resource::new(topic_name, |name| async move { get_topic(name).await });
    // Bumped after a test event is published, so only the events list reads again.
    let refresh = RwSignal::new(0_u32);
    let events_res = Resource::new(
        move || (topic_name(), refresh.get()),
        |(name, _)| async move { get_events(Some(name), 20).await },
    );
    let publish_open = RwSignal::new(false);
    let published = RwSignal::new(None::<String>);
    let on_published = Callback::new(move |event_id: String| {
        published.set(Some(event_id));
        refresh.update(|r| *r += 1);
    });
    let subs_res = Resource::new(|| (), |()| async move { get_subscriptions().await });

    view! {
        <ContentContainer data_testid="photon-topic-detail">
            <Flex vertical=true gap=SpacingSize::Size240.flex_gap()>
                <Flex gap=FlexGap::Medium wrap=FlexWrap::Wrap>
                    <Title3>"Topic: " {move || topic_name()}</Title3>
                    <TopicActions topic_res=topic_res publish_open=publish_open on_published=on_published />
                </Flex>
                {move || published.get().map(|event_id| view! {
                    <MessageBar intent=MessageBarIntent::Success attr:data-testid="photon-publish-notice">
                        <MessageBarBody>
                            <MessageBarTitle>"Test event published"</MessageBarTitle>
                            <Link href=photon_backend::photon_event_path(&event_id)>{event_id.clone()}</Link>
                        </MessageBarBody>
                    </MessageBar>
                })}

                {move || {
                    let resource = topic_ref(&topic_name());
                    view! {
                        <ResourceTabs resource=resource>
                            <Flex vertical=true gap=SpacingSize::Size240.flex_gap()>
                                <Suspense fallback=move || view! { <TopicMetaSkeleton /> }>
                                    {move || match topic_res.get() {
                                        Some(Ok(Some(row))) => view! {
                                            <TopicMetaCard topic=row.topic />
                                        }.into_any(),
                                        Some(Ok(None)) => view! { <MessageBar intent=MessageBarIntent::Warning>"Topic not found"</MessageBar> }.into_any(),
                                        Some(Err(e)) => server_fn_error_or_denied(&e, "see this topic's schema and events"),
                                        None => view! { <TopicMetaSkeleton /> }.into_any(),
                                    }}
                                </Suspense>

                                <Flex vertical=true gap=SpacingSize::Size160.flex_gap()>
                                    <Subtitle2>"Subscriptions for this topic"</Subtitle2>
                                    <Suspense fallback=move || view! { <TopicSubscriptionsTableSkeleton /> }>
                                        {move || {
                                            let name = topic_name();
                                            match subs_res.get() {
                                                Some(Ok(subs)) => {
                                                    let filtered: Vec<_> = subs
                                                        .iter()
                                                        .filter(|row| row.sub.topic_name == name)
                                                        .map(|row| row.sub.clone())
                                                        .collect();
                                                    view! {
                                                        <TopicSubscriptionsTable subs=filtered />
                                                    }.into_any()
                                                }
                                                _ => view! { <TopicSubscriptionsTableSkeleton /> }.into_any(),
                                            }
                                        }}
                                    </Suspense>
                                </Flex>

                                <Flex vertical=true gap=SpacingSize::Size160.flex_gap()>
                                    <Subtitle2>"Recent events"</Subtitle2>
                                    <Transition fallback=move || view! { <Card><EventsTableSkeleton columns=TOPIC_EVENT_COLUMNS /></Card> }>
                                        {move || {
                                            match events_res.get() {
                                                Some(Ok(events)) => view! {
                                                    <Card>
                                                        <EventsTable
                                                            events=events
                                                            columns=TOPIC_EVENT_COLUMNS
                                                        />
                                                    </Card>
                                                }.into_any(),
                                                // The schema card above already shows the denied state.
                                                Some(Err(e)) if denied_resource(&e.to_string()).is_some() => ().into_any(),
                                                Some(Err(e)) => server_fn_error_bar(&e),
                                                None => view! { <Card><EventsTableSkeleton columns=TOPIC_EVENT_COLUMNS /></Card> }.into_any(),
                                            }
                                        }}
                                    </Transition>
                                </Flex>
                            </Flex>
                        </ResourceTabs>
                    }
                }}
            </Flex>
        </ContentContainer>
    }
}
