//! One page of events as a DataTable, and what the Events list says when nothing matches.

// `#[component]` writes each prop name into its generated builder docs, where
// clippy's `doc_markdown` flags snake_case names. Backticks can't be added there.
#![allow(clippy::doc_markdown)]

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use leptos::prelude::*;
use orbital::components::{Body1, EmptyState, Link};
use orbital::primitives::{
    Button, ButtonAppearance, DataTable, DataTableColumnDef, DataTableEmptyView,
    DataTableErrorView, DataTableHeaderChromeConfig, DataTableLoadingStyle, DataTableSource,
    DataTableToolbarConfig, Flex, FlexAlign, FlexGap, ListViewConfig, PageFetcher, PagingMode,
    Timestamp,
};
use orbital_data::{DataRecord, DataValue};
use orbital_paging::{Page, PageRequest};

use crate::components::{list_fetch_error, single_page, ListErrorView};
use crate::server::{get_events_page, EventSummary, EventsPage, EventsQuery, EventsRange};

const fn no_events_message(range: EventsRange) -> &'static str {
    match range {
        EventsRange::LastHour => "No events in the last hour",
        EventsRange::Last24h => "No events in the last 24 hours",
        EventsRange::Last7d => "No events in the last 7 days",
        EventsRange::Custom => "No events in this range",
    }
}

/// What the list says when nothing matches: names the search and the range, and offers the
/// last 7 days when a search found nothing in a shorter preset.
pub fn events_empty_state(query: &EventsQuery, widen: Callback<()>) -> AnyView {
    let Some(q) = query.q.clone() else {
        let message = no_events_message(query.range);
        return view! {
            <div data-testid="photon-events-empty">
                <EmptyState message=message />
            </div>
        }
        .into_any();
    };
    let sentence = format!("No event or key matches {q} {}", query.range.phrase());
    let offer_week = matches!(query.range, EventsRange::LastHour | EventsRange::Last24h);
    view! {
        // EmptyState's call-to-action slot crashes rustc here (ICE), and its message
        // must be static, so the sentence and the button sit below it.
        <Flex vertical=true gap=FlexGap::Medium align=FlexAlign::Center attr:data-testid="photon-events-empty">
            <EmptyState message="Nothing found" />
            <Body1 block=true>{sentence}</Body1>
            {offer_week.then(|| view! {
                <Button
                    appearance=ButtonAppearance::Secondary
                    on_click=Callback::new(move |_| widen.run(()))
                >
                    "Search the last 7 days"
                </Button>
            })}
        </Flex>
    }
    .into_any()
}

fn event_record(event: EventSummary) -> DataRecord {
    DataRecord::new(
        event.event_id.clone(),
        HashMap::from([
            ("event_id".into(), DataValue::Text(event.event_id)),
            ("topic".into(), DataValue::Text(event.topic_name)),
            (
                "key".into(),
                DataValue::Text(event.topic_key.unwrap_or_default()),
            ),
            ("seq".into(), DataValue::Text(event.seq.to_string())),
            ("published".into(), DataValue::Text(event.created_at)),
        ]),
    )
}

/// One page of events as a server-source DataTable: the fetcher loads the page `query` names
/// and a failed load shows in the table's error slot, with the search, range and page kept in
/// the URL. Below 600px it shows as a list.
///
/// The fetcher reads `query` before its first await, so a new query fetches again. Each
/// loaded page lands in `loaded` for the caption and paging beside the table; it is cleared
/// when a load fails.
#[component]
pub fn EventsDataTable(
    /// The search, range and page.
    query: Memo<EventsQuery>,
    /// Show the Topic column.
    show_topic: bool,
    /// The page that loaded last.
    loaded: RwSignal<Option<EventsPage>>,
    /// Searches the last 7 days, for the empty state's button.
    widen: Callback<()>,
) -> impl IntoView {
    // False while a page loads, so the table reads as a skeleton to the page and its tests.
    let settled = RwSignal::new(false);
    let fetcher: PageFetcher = Arc::new(move |_request: PageRequest| {
        let q = query.get();
        settled.set(false);
        Box::pin(async move {
            let result = get_events_page(q.clone()).await;
            settled.set(true);
            match result {
                Ok(page) => {
                    let items = page.rows.iter().cloned().map(event_record).collect();
                    // A response for a query the reader has since left doesn't replace the page.
                    if query.get_untracked() == q {
                        loaded.set(Some(page));
                    }
                    Ok(single_page(items))
                }
                Err(e) => {
                    if query.get_untracked() == q {
                        loaded.set(None);
                    }
                    Err(list_fetch_error(&e))
                }
            }
        }) as Pin<Box<dyn Future<Output = Result<Page<DataRecord>, ServerFnError>> + Send>>
    });
    let source = DataTableSource::Server {
        fetcher,
        page_size: crate::server::EVENTS_PAGE_SIZE,
    };
    // An exact event id opens the event, so the table says nothing about it being empty.
    let opening = move || loaded.with(|p| p.as_ref().is_some_and(|p| p.exact_id.is_some()));
    let link_view = Arc::new(|record: DataRecord| {
        let id = record
            .get("event_id")
            .map_or_else(String::new, DataValue::display_string);
        let href = photon_backend::photon_event_path(&id);
        view! { <Link href=href>{id}</Link> }.into_any()
    });
    let published_view = Arc::new(|record: DataRecord| {
        let at = record
            .get("published")
            .map_or_else(String::new, DataValue::display_string);
        view! { <Timestamp value=at /> }.into_any()
    });
    let mut columns = vec![DataTableColumnDef::new("event_id", "Event")
        .with_sortable(false)
        .with_cell_view(link_view)];
    if show_topic {
        columns.push(DataTableColumnDef::new("topic", "Topic").with_sortable(false));
    }
    columns.extend([
        DataTableColumnDef::new("key", "Key").with_sortable(false),
        DataTableColumnDef::new("seq", "Seq").with_sortable(false),
        DataTableColumnDef::new("published", "Published")
            .with_sortable(false)
            .with_cell_view(published_view),
    ]);
    let mut list = ListViewConfig::new("event_id");
    list.secondary_fields = vec!["topic".into(), "key".into(), "published".into()];
    list.breakpoint_px = Some(600);

    view! {
        <div data-testid=move || if settled.get() { "photon-events-table" } else { "photon-table-skeleton" }>
            <DataTable
                data_source=source
                paging=PagingMode::None
                sortable=false
                columns=columns
                toolbar_config=DataTableToolbarConfig {
                    quick_search: false,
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
                list_view=list
                loading_style=DataTableLoadingStyle::SkeletonRows(5)
            >
                <DataTableErrorView slot>
                    <ListErrorView what="events" denied_purpose="see this topic's events" />
                </DataTableErrorView>
                <DataTableEmptyView slot>
                    {move || (!opening()).then(|| events_empty_state(&query.get_untracked(), widen))}
                </DataTableEmptyView>
            </DataTable>
        </div>
    }
}
