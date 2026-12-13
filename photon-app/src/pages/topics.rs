use std::collections::HashMap;
use std::sync::Arc;

use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use leptos_router::NavigateOptions;
use orbital::components::{Body1, ContentContainer, EmptyState, SpacingSize, Title3};
use orbital::primitives::{
    use_breakpoint_down, Badge, BadgeAppearance, BadgeColor, Breakpoint, DataRecord, DataTable,
    DataTableColumnDef, DataTableEmptyView, DataTableEvents, DataTableFeatures,
    DataTableHeaderChromeConfig, DataTableLoadingStyle, DataTableNoResultsView, DataTableRowModel,
    DataTableToolbarConfig, Flex, FlexAlign, FlexGap, Link, ListViewConfig, MessageBar,
    MessageBarIntent, PagingMode,
};
use photon_backend::SubscriptionHealth;

use crate::components::{ListLoadError, SubscriptionHealthBadge};
use crate::server::{get_topics, TopicRow};

/// Rows a loading table draws.
const SKELETON_ROWS: usize = 4;

/// The Key column's words: "Keyed by `order_id`" or "Not keyed".
#[must_use]
pub fn key_words(keyed_by: Option<&str>) -> String {
    keyed_by.map_or_else(|| "Not keyed".to_string(), |k| format!("Keyed by {k}"))
}

fn row_model(row: &TopicRow) -> DataTableRowModel {
    let topic = &row.topic;
    let has_access = row.has_access();
    let mut cells = HashMap::new();
    cells.insert("name".into(), topic.topic_name.clone());
    cells.insert("owner".into(), row.owner.clone());
    if has_access {
        cells.insert("key".into(), key_words(topic.keyed_by.as_deref()));
        cells.insert("events".into(), topic.event_count_24h.to_string());
        cells.insert("subs".into(), topic.subscription_count.to_string());
        cells.insert(
            "worst".into(),
            topic
                .worst_health
                .map_or_else(String::new, |h| h.query_key().to_string()),
        );
    } else {
        cells.insert("key".into(), String::new());
        cells.insert("events".into(), String::new());
        cells.insert("subs".into(), crate::permissions::NO_ACCESS.to_string());
        cells.insert("worst".into(), String::new());
    }
    DataTableRowModel::from_text_cells(topic.topic_name.clone(), cells)
}

fn cell_text(record: &DataRecord, field: &str) -> String {
    record
        .get(field)
        .map_or_else(String::new, orbital::primitives::DataValue::display_string)
}

fn columns() -> Vec<DataTableColumnDef> {
    let name_view = Arc::new(|record: DataRecord| {
        let href = photon_backend::photon_topic_path(&record.id);
        let testid = format!("topic-{}", record.id);
        view! {
            <span data-testid=testid>
                <Link href=href>{cell_text(&record, "name")}</Link>
            </span>
        }
        .into_any()
    });
    let key_view = Arc::new(|record: DataRecord| {
        let words = cell_text(&record, "key");
        if words.is_empty() {
            return ().into_any();
        }
        let color = if words.starts_with("Keyed") {
            BadgeColor::Informative
        } else {
            BadgeColor::Subtle
        };
        view! {
            <Badge appearance=BadgeAppearance::Tint color=color attr:data-testid="photon-topic-key">
                {words}
            </Badge>
        }
        .into_any()
    });
    let subs_view = Arc::new(|record: DataRecord| {
        let subs = cell_text(&record, "subs");
        if subs == crate::permissions::NO_ACCESS {
            return view! {
                <Badge appearance=BadgeAppearance::Outline color=BadgeColor::Subtle attr:data-testid="photon-topic-no-access">
                    {crate::permissions::NO_ACCESS}
                </Badge>
            }
            .into_any();
        }
        let worst = SubscriptionHealth::from_query_key(&cell_text(&record, "worst"));
        view! {
            <Flex gap=FlexGap::Small align=FlexAlign::Center>
                <span>{subs}</span>
                {worst.map(|health| view! { <SubscriptionHealthBadge health=health /> })}
            </Flex>
        }
        .into_any()
    });
    // Search reads the topic name only.
    vec![
        DataTableColumnDef::new("name", "Topic").with_cell_view(name_view),
        DataTableColumnDef::new("key", "Key")
            .with_cell_view(key_view)
            .with_filterable(false),
        DataTableColumnDef::new("owner", "Owner").with_filterable(false),
        DataTableColumnDef::new("events", "Events in 24 h").with_filterable(false),
        DataTableColumnDef::new("subs", "Subscribers")
            .with_cell_view(subs_view)
            .with_filterable(false),
    ]
}

/// The topics DataTable, with skeleton rows under the real headers while `loading`.
#[component]
fn TopicsTable(
    /// Every topic, by name.
    rows: Vec<TopicRow>,
    /// Still waiting for `get_topics`.
    #[prop(optional)]
    loading: bool,
) -> impl IntoView {
    let navigate = use_navigate();
    let is_narrow = use_breakpoint_down(Breakpoint::Md);
    let items = RwSignal::new(rows.iter().map(row_model).collect::<Vec<_>>());
    let loading = RwSignal::new(loading);
    let on_row_click = Callback::new(move |(id,): (String,)| {
        navigate(
            &photon_backend::photon_topic_path(&id),
            NavigateOptions::default(),
        );
    });

    move || {
        let narrow = is_narrow.get();
        view! {
        <DataTable
            items=items
            paging=PagingMode::None
            columns=columns()
            sortable=false
            loading=loading
            loading_style=DataTableLoadingStyle::SkeletonRows(SKELETON_ROWS)
            features=if narrow { DataTableFeatures::LIST_VIEW } else { DataTableFeatures::empty() }
            list_view=ListViewConfig::new("name")
                .with_secondary_fields(vec!["key".into(), "subs".into()])
            toolbar_config=DataTableToolbarConfig {
                quick_search: true,
                filter_panel: false,
                column_picker: false,
                pivot: false,
                export_menu: false,
            }
            header_chrome=DataTableHeaderChromeConfig {
                column_menu: false,
                column_filter_button: false,
                column_hide: false,
                show_table_grid: true,
            }
            events=DataTableEvents {
                on_row_click: Some(on_row_click),
                ..Default::default()
            }
        >
            <DataTableEmptyView slot>
                <div data-testid="photon-topics-empty">
                    <EmptyState
                        message="No topics yet"
                        description="A topic appears here once a service declares it with #[topic] and Photon starts."
                    />
                </div>
            </DataTableEmptyView>
            <DataTableNoResultsView slot>
                <MessageBar intent=MessageBarIntent::Info attr:data-testid="photon-topics-no-results">
                    "No topics match your search."
                </MessageBar>
            </DataTableNoResultsView>
        </DataTable>
        }
    }
}

/// Topic index: every registered topic with its key, owner, events in the last 24 hours and
/// its subscribers' worst health. "No access" rows show only the name and owner, so people
/// can ask.
#[component]
pub fn PhotonTopicsIndexPage() -> impl IntoView {
    crate::hydration::forget_server_resources();
    let topics_res = Resource::new(|| (), |()| async move { get_topics().await });

    view! {
        <ContentContainer data_testid="photon-topics">
            <Flex vertical=true gap=SpacingSize::Size240.flex_gap()>
                <Flex vertical=true gap=SpacingSize::Size40.flex_gap()>
                    <Title3>"Topics"</Title3>
                    <Body1>"Named streams that services publish to."</Body1>
                </Flex>

                <Suspense fallback=move || view! {
                    <div data-testid="photon-topics-skeleton">
                        <TopicsTable rows=vec![] loading=true />
                    </div>
                }>
                    {move || match topics_res.get() {
                        Some(Ok(rows)) => view! {
                            <div data-testid="photon-topics-table">
                                <TopicsTable rows=rows />
                            </div>
                        }
                        .into_any(),
                        Some(Err(e)) => view! {
                            <ListLoadError
                                what="topics"
                                error=e
                                on_retry=Callback::new(move |()| topics_res.refetch())
                            />
                        }
                        .into_any(),
                        None => view! {
                            <div data-testid="photon-topics-skeleton">
                                <TopicsTable rows=vec![] loading=true />
                            </div>
                        }
                        .into_any(),
                    }}
                </Suspense>
            </Flex>
        </ContentContainer>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_words_name_the_key_or_say_not_keyed() {
        assert_eq!(key_words(Some("order_id")), "Keyed by order_id");
        assert_eq!(key_words(None), "Not keyed");
    }
}
