// `#[component]` writes each prop name into its generated builder docs, where
// clippy's `doc_markdown` flags snake_case names. Backticks can't be added there.
#![allow(clippy::doc_markdown)]

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_query_map};
use leptos_router::NavigateOptions;
use orbital::components::{Body1, Caption1, ContentContainer, EmptyState, SpacingSize, Title3};
use orbital::primitives::{
    use_breakpoint_down, Badge, BadgeAppearance, BadgeColor, Breakpoint, DataRecord, DataTable,
    DataTableColumnDef, DataTableEmptyView, DataTableErrorView, DataTableEvents, DataTableFeatures,
    DataTableHeaderChromeConfig, DataTableLoadingStyle, DataTableNoResultsView, DataTableRowModel,
    DataTableSource, DataTableToolbarConfig, DataTableToolbarEnd, Flex, FlexGap, Link,
    ListViewConfig, MessageBar, MessageBarIntent, PageFetcher, PagingMode, Select, SelectBind,
    Timestamp,
};
use orbital_paging::{Page, PageRequest};
use photon_backend::SubscriptionHealth;

use crate::components::{
    list_fetch_error, record_matches, search_words, single_page, ListErrorView,
    SubscriptionHealthBadge, YoursBadge,
};
use crate::server::{get_subscriptions, SubscriptionRow};

/// Rows a loading table draws.
const SKELETON_ROWS: usize = 5;

/// The columns the search reads.
const SEARCH_FIELDS: &[&str] = &["name", "topic", "owner", "health", "waiting", "handled"];

/// Keeps the rows that match the Health filter (`None` is Any health). No access rows have
/// no health, so a filter hides them.
#[must_use]
pub fn filter_by_health(
    rows: &[SubscriptionRow],
    health: Option<SubscriptionHealth>,
) -> Vec<SubscriptionRow> {
    rows.iter()
        .filter(|row| health.is_none_or(|h| row.has_access() && row.sub.health == h))
        .cloned()
        .collect()
}

/// The empty state's message: it names the Health filter when one is set.
#[must_use]
pub const fn empty_message(health: Option<SubscriptionHealth>) -> &'static str {
    match health {
        None => "No subscriptions",
        Some(SubscriptionHealth::Failing) => "No subscriptions are Failing",
        Some(SubscriptionHealth::Stalled) => "No subscriptions are Stalled",
        Some(SubscriptionHealth::Paused) => "No subscriptions are Paused",
        Some(SubscriptionHealth::CatchingUp) => "No subscriptions are Catching up",
        Some(SubscriptionHealth::NotStarted) => "No subscriptions are Not started",
        Some(SubscriptionHealth::Healthy) => "No subscriptions are Healthy",
    }
}

/// What the Yours cell holds for the reader's own rows; empty for the rest.
const YOURS: &str = "Yours";

fn row_model(row: &SubscriptionRow) -> DataTableRowModel {
    let sub = &row.sub;
    let has_access = row.has_access();
    let mut cells = HashMap::new();
    cells.insert("name".into(), sub.subscription_name.clone());
    cells.insert("topic".into(), sub.topic_name.clone());
    cells.insert("owner".into(), row.owner.clone());
    cells.insert(
        "yours".into(),
        if row.yours { YOURS } else { "" }.to_string(),
    );
    cells.insert(
        "health".into(),
        if has_access {
            sub.health.label().to_string()
        } else {
            crate::permissions::NO_ACCESS.to_string()
        },
    );
    cells.insert(
        "waiting".into(),
        if has_access {
            photon_backend::waiting_text(sub)
        } else {
            String::new()
        },
    );
    cells.insert(
        "handled".into(),
        if has_access {
            sub.last_handled_at
                .clone()
                .unwrap_or_else(|| "Never".to_string())
        } else {
            String::new()
        },
    );
    DataTableRowModel::from_text_cells(sub.subscription_id.clone(), cells)
}

/// The health a cell's word names ("Catching up"); `None` for "No access".
fn health_from_label(label: &str) -> Option<SubscriptionHealth> {
    SubscriptionHealth::ALL
        .into_iter()
        .find(|h| h.label() == label)
}

fn cell_text(record: &DataRecord, field: &str) -> String {
    record
        .get(field)
        .map_or_else(String::new, orbital::primitives::DataValue::display_string)
}

fn columns() -> Vec<DataTableColumnDef> {
    let name_view = Arc::new(|record: DataRecord| {
        let href = photon_backend::photon_subscription_path(&record.id);
        let yours = cell_text(&record, "yours") == YOURS;
        view! {
            <Flex gap=FlexGap::Small>
                <Link href=href>{cell_text(&record, "name")}</Link>
                {yours.then(|| view! { <YoursBadge /> })}
            </Flex>
        }
        .into_any()
    });
    // An instant goes through Timestamp; "Never" and the blank No access cell stay as text.
    let handled_view = Arc::new(|record: DataRecord| {
        let value = cell_text(&record, "handled");
        if chrono::DateTime::parse_from_rfc3339(&value).is_ok() {
            view! { <Timestamp value=value /> }.into_any()
        } else {
            view! { <Caption1>{value}</Caption1> }.into_any()
        }
    });
    let health_view = Arc::new(|record: DataRecord| {
        let label = cell_text(&record, "health");
        health_from_label(&label).map_or_else(
            || {
                view! {
                    <Badge appearance=BadgeAppearance::Outline color=BadgeColor::Subtle>
                        {crate::permissions::NO_ACCESS}
                    </Badge>
                }
                .into_any()
            },
            |health| view! { <SubscriptionHealthBadge health=health /> }.into_any(),
        )
    });
    let caption_view = |field: &'static str| {
        Arc::new(move |record: DataRecord| {
            view! { <Caption1>{cell_text(&record, field)}</Caption1> }.into_any()
        })
    };
    vec![
        DataTableColumnDef::new("name", "Subscription").with_cell_view(name_view),
        DataTableColumnDef::new("topic", "Topic"),
        DataTableColumnDef::new("owner", "Owner"),
        DataTableColumnDef::new("health", "Health").with_cell_view(health_view),
        DataTableColumnDef::new("waiting", "Waiting").with_cell_view(caption_view("waiting")),
        DataTableColumnDef::new("handled", "Last handled").with_cell_view(handled_view),
    ]
}

/// Subscriptions as a server-source list: one fetch returns every row that matches the search
/// and the Health filter, and a failed fetch shows in the table's error slot.
///
/// The fetcher reads `health` before its first await, so the table fetches again when the
/// Select changes, without rebuilding the table or clearing its search.
fn subscriptions_source(
    health: RwSignal<String>,
    loaded: RwSignal<bool>,
    some_hidden: RwSignal<bool>,
) -> DataTableSource {
    let fetcher: PageFetcher = Arc::new(move |request: PageRequest| {
        let selected = SubscriptionHealth::from_query_key(&health.get());
        let words = search_words(&request);
        Box::pin(async move {
            let result = get_subscriptions().await;
            loaded.set(true);
            let rows = result.map_err(|e| list_fetch_error(&e))?;
            some_hidden.set(rows.iter().any(|r| !r.has_access()));
            let items = filter_by_health(&rows, selected)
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

/// The subscriptions DataTable: worst first as the server sorted them, the Health Select on
/// the search row, and skeleton rows under the real headers while the rows load.
#[component]
fn SubscriptionsTable(
    /// The Health Select's value (a `query_key`, or empty for Any health).
    health: RwSignal<String>,
    /// Set once the first fetch ends, whether it loaded or failed.
    loaded: RwSignal<bool>,
    /// Set when some loaded row is "No access".
    some_hidden: RwSignal<bool>,
) -> impl IntoView {
    let navigate = use_navigate();
    let is_narrow = use_breakpoint_down(Breakpoint::Md);
    let selected = move || SubscriptionHealth::from_query_key(&health.get());
    let source = subscriptions_source(health, loaded, some_hidden);
    let on_row_click = Callback::new(move |(id,): (String,)| {
        navigate(
            &photon_backend::photon_subscription_path(&id),
            NavigateOptions::default(),
        );
    });

    // Rebuilt when the breakpoint flips (once, on the first measure) so narrow screens get the
    // list view; the rows and the Health filter live outside and carry over.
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
                .with_secondary_fields(vec!["health".into(), "waiting".into()])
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
            <DataTableToolbarEnd slot>
                <div data-testid="photon-health-filter">
                    <Select bind=SelectBind::new(health)>
                        <option value="">"Any health"</option>
                        {SubscriptionHealth::ALL
                            .into_iter()
                            .map(|h| view! { <option value=h.query_key()>{h.label()}</option> })
                            .collect_view()}
                    </Select>
                </div>
            </DataTableToolbarEnd>
            <DataTableErrorView slot>
                <ListErrorView what="subscriptions" />
            </DataTableErrorView>
            <DataTableEmptyView slot>
                <div data-testid="photon-subscriptions-empty">
                    {move || view! { <EmptyState message=empty_message(selected()) /> }}
                </div>
            </DataTableEmptyView>
            <DataTableNoResultsView slot>
                <MessageBar intent=MessageBarIntent::Info>
                    "No subscriptions match your search."
                </MessageBar>
            </DataTableNoResultsView>
        </DataTable>
        }
    }
}

/// Subscription index: every subscription with its health, worst first, with search and a
/// Health filter kept in `?health=`. "No access" rows show only the name, topic and owner,
/// so people can ask.
#[component]
pub fn PhotonSubscriptionsIndexPage() -> impl IntoView {
    crate::hydration::forget_server_resources();
    let navigate = use_navigate();
    let query = use_query_map();
    let url_health = Memo::new(move |_| query.read().get("health").unwrap_or_default());
    let health = RwSignal::new(url_health.get_untracked());
    // Select → URL (replace, no scroll), and URL (back/forward) → Select.
    Effect::new(move |_| {
        let value = health.get();
        if value != url_health.get_untracked() {
            let href = if value.is_empty() {
                "/photon/subscriptions".to_string()
            } else {
                format!("/photon/subscriptions?health={value}")
            };
            navigate(
                &href,
                NavigateOptions {
                    replace: true,
                    scroll: false,
                    ..NavigateOptions::default()
                },
            );
        }
    });
    Effect::new(move |_| {
        let value = url_health.get();
        if value != health.get_untracked() {
            health.set(value);
        }
    });

    let loaded = RwSignal::new(false);
    let some_hidden = RwSignal::new(false);

    view! {
        <ContentContainer data_testid="photon-subscriptions">
            <Flex vertical=true gap=SpacingSize::Size240.flex_gap()>
                <Flex vertical=true gap=SpacingSize::Size40.flex_gap()>
                    <Title3>"Subscriptions"</Title3>
                    <Body1>"Handlers that read a topic, worst first."</Body1>
                </Flex>

                {move || some_hidden.get().then(|| view! {
                    <MessageBar intent=MessageBarIntent::Info attr:data-testid="photon-subscriptions-no-access">
                        "You can see every subscription's name and owner. Health and events show on the ones your teams can view."
                    </MessageBar>
                })}
                <div data-testid=move || if loaded.get() { "photon-subscriptions-table" } else { "photon-subscriptions-skeleton" }>
                    <SubscriptionsTable health=health loaded=loaded some_hidden=some_hidden />
                </div>
            </Flex>
        </ContentContainer>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use photon_backend::SubscriptionSummary;

    fn row(name: &str, health: SubscriptionHealth, access: &str) -> SubscriptionRow {
        SubscriptionRow {
            sub: SubscriptionSummary {
                subscription_id: format!("t:{name}"),
                subscription_name: name.into(),
                health,
                ..SubscriptionSummary::default()
            },
            access: access.into(),
            owner: "Warehouse".into(),
            owners: vec!["Warehouse".into()],
            yours: false,
        }
    }

    #[test]
    fn health_filter_keeps_matching_rows_in_order() {
        let rows = vec![
            row("a", SubscriptionHealth::Failing, "Owner"),
            row("b", SubscriptionHealth::Stalled, "Can view"),
            row(
                "c",
                SubscriptionHealth::Stalled,
                crate::permissions::NO_ACCESS,
            ),
            row("d", SubscriptionHealth::Healthy, "Owner"),
        ];
        assert_eq!(filter_by_health(&rows, None).len(), 4);
        let stalled = filter_by_health(&rows, Some(SubscriptionHealth::Stalled));
        let names: Vec<_> = stalled
            .iter()
            .map(|r| r.sub.subscription_name.as_str())
            .collect();
        assert_eq!(names, ["b"]);
        assert_eq!(
            filter_by_health(&rows, Some(SubscriptionHealth::Paused)),
            vec![]
        );
    }

    #[test]
    fn health_cells_hold_the_word() {
        assert_eq!(
            health_from_label("Catching up"),
            Some(SubscriptionHealth::CatchingUp)
        );
        assert_eq!(health_from_label(crate::permissions::NO_ACCESS), None);
    }

    #[test]
    fn empty_state_names_the_filter() {
        assert_eq!(empty_message(None), "No subscriptions");
        assert_eq!(
            empty_message(Some(SubscriptionHealth::Stalled)),
            "No subscriptions are Stalled"
        );
    }
}
