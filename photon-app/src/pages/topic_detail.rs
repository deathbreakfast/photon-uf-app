// `#[component]` writes each prop name into its generated builder docs, where
// clippy's `doc_markdown` flags snake_case names. Backticks can't be added there.
#![allow(clippy::doc_markdown)]

use leptos::prelude::*;
use leptos_router::hooks::use_params_map;
use orbital::components::{Body1, ContentContainer, SpacingSize, Title3};
use orbital::primitives::{
    Badge, BadgeAppearance, BadgeColor, Breadcrumb, BreadcrumbButton, BreadcrumbDivider,
    BreadcrumbItem, Button, ButtonAppearance, Flex, FlexAlign, FlexGap, FlexWrap, Link, MessageBar,
    MessageBarBody, MessageBarIntent, MessageBarTitle,
};

use crate::components::{
    server_fn_error_bar, server_fn_error_or_denied, topic_hint, DeniedAction, EventsBrowser,
    NotFoundCard, PublishTestDialog, ResourceTabs, SubscribersCard, TopicSchemaCard,
    TopicSchemaCardSkeleton, TopicSubscriptionsTable, TopicSubscriptionsTableSkeleton,
};
use crate::pages::topics::key_words;
use crate::permissions::topic_ref;
use crate::server::{get_subscriptions, get_topic, get_topics, TopicRow};

/// The line under the title: "Owner: Orders · 318 events in 24 h".
#[must_use]
pub fn topic_caption(owner: &str, events_24h: u64) -> String {
    let events = if events_24h == 1 {
        "1 event".to_string()
    } else {
        format!("{events_24h} events")
    };
    format!("Owner: {owner} \u{b7} {events} in 24 h")
}

/// What the topic page says when nothing arrived in the last 24 hours, naming the day of the
/// last event when there was one.
#[must_use]
pub fn no_events_line(last_event_at: Option<&str>) -> String {
    let last = last_event_at.and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok());
    last.map_or_else(
        || "No events in the last 24 hours. Nothing has been published to this topic yet.".into(),
        |at| {
            format!(
                "No events in the last 24 hours. The last one was published on {}.",
                at.format("%b %-d")
            )
        },
    )
}

/// "No topic called order.created", naming the topic the reader likely meant once the topic
/// names load, and Back to Topics.
#[component]
fn TopicNotFound(
    /// The name in the address.
    name: String,
) -> impl IntoView {
    // Loaded in the browser after hydration, like the events toolbar's topic list, so the
    // server render and hydration agree; the hint names the close topic once it arrives.
    let load_topics = Action::new(|(): &()| async move { get_topics().await });
    Effect::new(move |_| {
        load_topics.dispatch(());
    });
    let title = format!("No topic called {name}");
    let hint = Signal::derive(move || {
        let names: Vec<String> = load_topics
            .value()
            .get()
            .and_then(Result::ok)
            .unwrap_or_default()
            .into_iter()
            .map(|row| row.topic.topic_name)
            .collect();
        topic_hint(&name, &names)
    });
    view! {
        <NotFoundCard
            title=title
            hint=hint
            action="Back to Topics"
            href=crate::paths::TOPICS.to_string()
        />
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

/// "Test event published" with a link to the new event.
fn published_notice(event_id: &str) -> impl IntoView {
    let href = photon_backend::photon_event_path(event_id);
    let label = event_id.to_string();
    view! {
        <MessageBar intent=MessageBarIntent::Success attr:data-testid="photon-publish-notice">
            <MessageBarBody>
                <MessageBarTitle>"Test event published"</MessageBarTitle>
                <Link href=href>{label}</Link>
            </MessageBarBody>
        </MessageBar>
    }
}

/// The topic page: breadcrumb, the name with its key, owner and 24-hour count, then tabs.
/// Overview has the schema as fields and the subscribers with their health; Events lists
/// this topic's events with the events page's search; Access is the shared Access card.
/// Readers with Run get Publish test event; readers who can view it but lack Run see the
/// button disabled, with a way to ask for access.
///
/// Without View on the topic, the schema gives way to the shared denied state with Request
/// access; the title and the subscribers stay.
#[component]
#[allow(clippy::too_many_lines)] // one page: header, actions and tabs share the topic resource
pub fn PhotonTopicDetailPage() -> impl IntoView {
    crate::hydration::forget_server_resources();
    let params = use_params_map();
    let topic_name = move || params.get().get("topic_name").unwrap_or_default();

    let topic_res = Resource::new(topic_name, |name| async move { get_topic(name).await });
    let subs_res = Resource::new(|| (), |()| async move { get_subscriptions().await });
    let loaded = move || topic_res.get().and_then(Result::ok).flatten();
    let publish_open = RwSignal::new(false);
    let published = RwSignal::new(None::<String>);
    let on_published = Callback::new(move |event_id: String| published.set(Some(event_id)));

    view! {
        <ContentContainer data_testid="photon-topic-detail">
            <Flex vertical=true gap=SpacingSize::Size240.flex_gap()>
                <Breadcrumb>
                    <BreadcrumbItem>
                        <BreadcrumbButton href="/photon/topics">"Topics"</BreadcrumbButton>
                    </BreadcrumbItem>
                    <BreadcrumbDivider />
                    <BreadcrumbItem>
                        <BreadcrumbButton current=true>{topic_name}</BreadcrumbButton>
                    </BreadcrumbItem>
                </Breadcrumb>

                <Flex vertical=true gap=SpacingSize::Size40.flex_gap()>
                    <Flex wrap=FlexWrap::Wrap gap=FlexGap::Medium align=FlexAlign::Center>
                        <div data-testid="photon-topic-title">
                            <Title3>{topic_name}</Title3>
                        </div>
                        <Transition fallback=|| ()>
                            {move || loaded().and_then(|row| row.topic.keyed_by).map(|k| view! {
                                <Badge appearance=BadgeAppearance::Tint color=BadgeColor::Informative attr:data-testid="photon-topic-key">
                                    {key_words(Some(&k))}
                                </Badge>
                            })}
                        </Transition>
                        <TopicActions topic_res=topic_res publish_open=publish_open on_published=on_published />
                    </Flex>
                    <Transition fallback=|| ()>
                        {move || loaded().map(|row| view! {
                            <div data-testid="photon-topic-caption">
                                <Body1>{topic_caption(&row.owner, row.topic.event_count_24h)}</Body1>
                            </div>
                        })}
                    </Transition>
                </Flex>
                {move || published.get().map(|event_id| published_notice(&event_id))}

                {move || {
                    let name = topic_name();
                    let resource = topic_ref(&name);
                    let events_topic = name.clone();
                    view! {
                        <ResourceTabs
                            resource=resource
                            events=std::sync::Arc::new(move || view! {
                                <EventsBrowser topic=events_topic.clone() />
                            }.into_any())
                        >
                            <Flex vertical=true gap=SpacingSize::Size240.flex_gap()>
                                <Suspense fallback=move || view! { <TopicSchemaCardSkeleton /> }>
                                    {move || match topic_res.get() {
                                        Some(Ok(Some(row))) => {
                                            let quiet = (row.topic.event_count_24h == 0).then(|| {
                                                no_events_line(row.topic.last_event_at.as_deref())
                                            });
                                            view! {
                                                {quiet.map(|line| view! {
                                                    <MessageBar intent=MessageBarIntent::Info attr:data-testid="photon-topic-no-events">
                                                        {line}
                                                    </MessageBar>
                                                })}
                                                <TopicSchemaCard schema_json=row.topic.schema_json />
                                            }.into_any()
                                        }
                                        Some(Ok(None)) => view! { <TopicNotFound name=topic_name() /> }.into_any(),
                                        Some(Err(e)) => server_fn_error_or_denied(&e, "see this topic's schema and events"),
                                        None => view! { <TopicSchemaCardSkeleton /> }.into_any(),
                                    }}
                                </Suspense>

                                <SubscribersCard>
                                    <Suspense fallback=move || view! { <TopicSubscriptionsTableSkeleton /> }>
                                        {
                                            let name = name.clone();
                                            move || match subs_res.get() {
                                                Some(Ok(rows)) => {
                                                    let rows: Vec<_> = rows
                                                        .into_iter()
                                                        .filter(|row| row.sub.topic_name == name)
                                                        .collect();
                                                    view! { <TopicSubscriptionsTable rows=rows /> }.into_any()
                                                }
                                                Some(Err(e)) => server_fn_error_bar(&e),
                                                None => view! { <TopicSubscriptionsTableSkeleton /> }.into_any(),
                                            }
                                        }
                                    </Suspense>
                                </SubscribersCard>
                            </Flex>
                        </ResourceTabs>
                    }
                }}
            </Flex>
        </ContentContainer>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_names_the_owner_and_the_count() {
        assert_eq!(
            topic_caption("Orders", 318),
            "Owner: Orders \u{b7} 318 events in 24 h"
        );
        assert_eq!(
            topic_caption("Orders", 1),
            "Owner: Orders \u{b7} 1 event in 24 h"
        );
    }

    #[test]
    fn no_events_line_names_the_last_day_when_known() {
        assert_eq!(
            no_events_line(Some("2026-10-20T08:00:00+00:00")),
            "No events in the last 24 hours. The last one was published on Oct 20."
        );
        assert_eq!(
            no_events_line(None),
            "No events in the last 24 hours. Nothing has been published to this topic yet."
        );
    }
}
