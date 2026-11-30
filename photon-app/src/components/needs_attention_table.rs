//! Needs attention table for the Photon dashboard: the subscriptions that are Failing or
//! Stalled, with why and who owns them.

use leptos::prelude::*;
use orbital::components::EmptyState;
use orbital::primitives::{
    Link, Table, TableBody, TableCell, TableHeader, TableHeaderCell, TableRow,
};

use crate::components::skeletons::TableSkeleton;
use crate::components::SubscriptionHealthBadge;
use crate::server::SubscriptionRow;

/// The rows Needs attention lists: Failing and Stalled subscriptions the reader can see,
/// worst first. Paused subscriptions show on the Subscriptions page, not here.
#[must_use]
pub fn needs_attention_rows(rows: Vec<SubscriptionRow>) -> Vec<SubscriptionRow> {
    let mut rows: Vec<_> = rows
        .into_iter()
        .filter(|row| row.has_access() && photon_backend::needs_attention(row.sub.health))
        .collect();
    rows.sort_by(|a, b| {
        a.sub
            .health
            .cmp(&b.sub.health)
            .then_with(|| a.sub.subscription_name.cmp(&b.sub.subscription_name))
    });
    rows
}

/// Subscription, Health, Why and Owner for each subscription that needs attention, or
/// "Every subscription is keeping up" when none does.
#[component]
pub fn NeedsAttentionTable(
    /// Rows from [`needs_attention_rows`].
    rows: Vec<SubscriptionRow>,
) -> impl IntoView {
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
                    <TableCell><Link href=href>{sub.subscription_name}</Link></TableCell>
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
}
