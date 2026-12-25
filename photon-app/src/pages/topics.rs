use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use leptos_router::NavigateOptions;
use orbital::components::{Body1, ContentContainer, EmptyState, SpacingSize, Title3};
use orbital::primitives::{
    use_breakpoint_down, Badge, BadgeAppearance, BadgeColor, Breakpoint, DataRecord, DataTable,
    DataTableColumnDef, DataTableEmptyView, DataTableErrorView, DataTableEvents, DataTableFeatures,
    DataTableHeaderChromeConfig, DataTableLoadingStyle, DataTableNoResultsView, DataTableRowModel,
    DataTableSource, DataTableToolbarConfig, Flex, FlexAlign, FlexGap, Link, ListViewConfig,
    MessageBar, MessageBarIntent, PageFetcher, PagingMode,
};
use orbital_paging::{Page, PageRequest};
use photon_backend::SubscriptionHealth;

use crate::components::{
    list_fetch_error, record_matches, search_words, single_page, ListErrorView,
    SubscriptionHealthBadge,
};
use crate::server::{get_topics, TopicRow};

/// Rows a loading table draws.
const SKELETON_ROWS: usize = 4;

/// The columns the search reads: the topic name only.
const SEARCH_FIELDS: &[&str] = &["name"];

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

/// Topics as a server-source list: one fetch returns every topic the search matches, and a
/// failed fetch shows in the table's error slot.
fn topics_source(loaded: RwSignal<bool>) -> DataTableSource {
    let fetcher: PageFetcher = Arc::new(move |request: PageRequest| {
        let words = search_words(&request);
        Box::pin(async move {
            let result = get_topics().await;
            loaded.set(true);
            let rows = result.map_err(|e| list_fetch_error(&e))?;
            let items = rows
                .iter()
                .map(|row| row_model(row).record)
                .filter(|record| record_matches(record, SEARCH_FIELDS, &words))
                .collect();
            Ok(single_page(items))
        }) as Pin<Box<dyn Future<Output = Result<Page<DataRecord>, ServerFnError>> + Send>>
    });
    DataTableSource::Server {
        fetcher,
        page_size: 1000,
    }
}

/// The topics DataTable, with skeleton rows under the real headers while the topics load.
#[component]
fn TopicsTable(
    /// Set once the first fetch ends, whether it loaded or failed.
    loaded: RwSignal<bool>,
) -> impl IntoView {
    let navigate = use_navigate();
    let is_narrow = use_breakpoint_down(Breakpoint::Md);
    let source = topics_source(loaded);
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
            data_source=source.clone()
            paging=PagingMode::None
            columns=columns()
            sortable=false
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
            <DataTableErrorView slot>
                <ListErrorView what="topics" />
            </DataTableErrorView>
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
    let loaded = RwSignal::new(false);

    view! {
        <ContentContainer data_testid="photon-topics">
            <Flex vertical=true gap=SpacingSize::Size240.flex_gap()>
                <Flex vertical=true gap=SpacingSize::Size40.flex_gap()>
                    <Title3>"Topics"</Title3>
                    <Body1>"Named streams that services publish to."</Body1>
                </Flex>

                <div data-testid=move || if loaded.get() { "photon-topics-table" } else { "photon-topics-skeleton" }>
                    <TopicsTable loaded=loaded />
                </div>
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
