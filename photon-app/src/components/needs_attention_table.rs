//! Needs attention table for the Photon dashboard: the subscriptions that are Failing or
//! Stalled, with why and who owns them.

// `#[component]` writes each prop name into its generated builder docs, where
// clippy's `doc_markdown` flags snake_case names. Backticks can't be added there.
#![allow(clippy::doc_markdown)]

use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use leptos_router::NavigateOptions;
use orbital::components::EmptyState;
use orbital::primitives::{
    Button, ButtonAppearance, Flex, FlexAlign, FlexGap, Link, Table, TableBody, TableCell,
    TableHeader, TableHeaderCell, TableRow,
};

use crate::components::skeletons::TableSkeleton;
use crate::components::{SubscriptionHealthBadge, YoursBadge};
use crate::server::SubscriptionRow;

/// The rows Needs attention lists: Failing and Stalled subscriptions the reader can see,
/// worst first, keeping the server's order within each health (the reader's own first, then
/// by name). Paused subscriptions show on the Subscriptions page, not here.
#[must_use]
pub fn needs_attention_rows(rows: Vec<SubscriptionRow>) -> Vec<SubscriptionRow> {
    let mut rows: Vec<_> = rows
        .into_iter()
        .filter(|row| row.has_access() && photon_backend::needs_attention(row.sub.health))
        .collect();
    rows.sort_by_key(|row| row.sub.health);
    rows
}

/// Subscription, Health, Why and Owner for each subscription that needs attention, or
/// "Every subscription is keeping up" when none does. A reader who can view no subscription
/// at all gets "Nothing you can view needs attention" and a way to the full list.
#[component]
pub fn NeedsAttentionTable(
    /// Rows from [`needs_attention_rows`].
    rows: Vec<SubscriptionRow>,
    /// Whether the reader can view at least one subscription.
    #[prop(default = true)]
    can_view_any: bool,
) -> impl IntoView {
    if rows.is_empty() && !can_view_any {
        let navigate = use_navigate();
        return view! {
            // EmptyState's call-to-action slot crashes rustc (ICE), so the button sits below.
            <Flex vertical=true gap=FlexGap::Medium align=FlexAlign::Center attr:data-testid="photon-needs-attention-none-viewable">
                <EmptyState
                    message="Nothing you can view needs attention"
                    description="Health shows on the subscriptions your teams can view."
                />
                <Button
                    appearance=ButtonAppearance::Secondary
                    attr:data-testid="photon-open-subscriptions"
                    on_click=Callback::new(move |_| {
                        navigate(crate::paths::SUBSCRIPTIONS, NavigateOptions::default());
                    })
                >
                    "Open Subscriptions"
                </Button>
            </Flex>
        }
        .into_any();
    }
    if rows.is_empty() {
        return view! {
            <div data-testid="photon-needs-attention-empty">
                <EmptyState
                    message="Every subscription is keeping up"
                    description="Nothing is failing or stalled."
                />
            </div>
        }
        .into_any();
    }
    let (style_sheet, class_names) = turf::inline_style_sheet_values! {
        .Table { width: 100%; }
    };
    let now = chrono::Utc::now();
    let body = rows
        .into_iter()
        .map(|row| {
            let sub = row.sub;
            let href = photon_backend::photon_subscription_path(&sub.subscription_id);
            let why = photon_backend::attention_why(&sub, now);
            view! {
                <TableRow attr:data-testid="photon-needs-attention-row">
                    <TableCell>
                        <Flex gap=FlexGap::Small>
                            <Link href=href>{sub.subscription_name}</Link>
                            {row.yours.then(|| view! { <YoursBadge /> })}
                        </Flex>
                    </TableCell>
                    <TableCell><SubscriptionHealthBadge health=sub.health /></TableCell>
                    <TableCell>{why}</TableCell>
                    <TableCell>{row.owner}</TableCell>
                </TableRow>
            }
        })
        .collect_view();

    view! {
        <style>{style_sheet}</style>
        <Table class=class_names.table attr:data-testid="photon-needs-attention-table">
            <TableHeader>
                <TableRow>
                    <TableHeaderCell>"Subscription"</TableHeaderCell>
                    <TableHeaderCell>"Health"</TableHeaderCell>
                    <TableHeaderCell>"Why"</TableHeaderCell>
                    <TableHeaderCell>"Owner"</TableHeaderCell>
                </TableRow>
            </TableHeader>
            <TableBody>{body}</TableBody>
        </Table>
    }
    .into_any()
}

/// Loading state for [`NeedsAttentionTable`]: its header row over placeholder rows.
#[component]
pub fn NeedsAttentionTableSkeleton() -> impl IntoView {
    view! {
        <TableSkeleton
            columns=vec![("Subscription", "140px"), ("Health", "56px"), ("Why", "200px"), ("Owner", "80px")]
            rows=2
        />
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use photon_backend::{SubscriptionHealth, SubscriptionSummary};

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
    fn lists_failing_then_stalled_the_reader_can_see() {
        let rows = vec![
            row("warehouse", SubscriptionHealth::Stalled, "Can view"),
            row("paused", SubscriptionHealth::Paused, "Owner"),
            row("email", SubscriptionHealth::Failing, "Owner"),
            row("ok", SubscriptionHealth::Healthy, "Owner"),
            row(
                "hidden",
                SubscriptionHealth::Failing,
                crate::permissions::NO_ACCESS,
            ),
        ];
        let names: Vec<_> = needs_attention_rows(rows)
            .into_iter()
            .map(|r| r.sub.subscription_name)
            .collect();
        assert_eq!(names, vec!["email", "warehouse"]);
    }

    #[test]
    fn keeps_the_servers_order_within_a_health() {
        // The server puts the reader's own rows first within each health.
        let mut mine = row("zeta", SubscriptionHealth::Failing, "Owner");
        mine.yours = true;
        let rows = vec![
            mine,
            row("alpha", SubscriptionHealth::Failing, "Can view"),
            row("beta", SubscriptionHealth::Stalled, "Can view"),
        ];
        let names: Vec<_> = needs_attention_rows(rows)
            .into_iter()
            .map(|r| r.sub.subscription_name)
            .collect();
        assert_eq!(names, vec!["zeta", "alpha", "beta"]);
    }
}
