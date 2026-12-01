//! Subscribers card for the topic page: each subscription on the topic with its health,
//! what's waiting and its owner.

use leptos::prelude::*;
use orbital::components::{Card, CardContent, CardHeader, EmptyState, Subtitle2};
use orbital::primitives::{
    Badge, BadgeAppearance, BadgeColor, Link, Table, TableBody, TableCell, TableHeader,
    TableHeaderCell, TableRow,
};

use crate::components::skeletons::TableSkeleton;
use crate::components::SubscriptionHealthBadge;
use crate::server::SubscriptionRow;

/// The card's frame: the "Subscribers" heading over `children`.
#[component]
pub fn SubscribersCard(children: Children) -> impl IntoView {
    view! {
        <div data-testid="photon-topic-subscribers">
            <Card>
                <CardHeader>
                    <Subtitle2>"Subscribers"</Subtitle2>
                </CardHeader>
                <CardContent>{children()}</CardContent>
            </Card>
        </div>
    }
}

/// Subscription, Health, Waiting and Owner for the topic's subscriptions. "No access" rows
/// show only the name and owner.
#[component]
pub fn TopicSubscriptionsTable(
    /// Subscriptions on the topic.
    rows: Vec<SubscriptionRow>,
) -> impl IntoView {
    if rows.is_empty() {
        return view! { <EmptyState message="No subscriptions read this topic yet" /> }.into_any();
    }
    let (style_sheet, class_names) = turf::inline_style_sheet_values! {
        .Table { width: 100%; }
    };
    let body = rows
        .into_iter()
        .map(|row| {
            let has_access = row.has_access();
            let sub = row.sub;
            let href = photon_backend::photon_subscription_path(&sub.subscription_id);
            let waiting = has_access.then(|| photon_backend::waiting_text(&sub));
            let health = sub.health;
            view! {
                <TableRow attr:data-testid="photon-topic-subscriber-row">
                    <TableCell><Link href=href>{sub.subscription_name}</Link></TableCell>
                    <TableCell>
                        {if has_access {
                            view! { <SubscriptionHealthBadge health=health /> }.into_any()
                        } else {
                            view! {
                                <Badge appearance=BadgeAppearance::Outline color=BadgeColor::Subtle>
                                    {crate::permissions::NO_ACCESS}
                                </Badge>
                            }
                            .into_any()
                        }}
                    </TableCell>
                    <TableCell>{waiting}</TableCell>
                    <TableCell>{row.owner}</TableCell>
                </TableRow>
            }
        })
        .collect_view();

    view! {
        <style>{style_sheet}</style>
        <Table class=class_names.table>
            <TableHeader>
                <TableRow>
                    <TableHeaderCell>"Subscription"</TableHeaderCell>
                    <TableHeaderCell>"Health"</TableHeaderCell>
                    <TableHeaderCell>"Waiting"</TableHeaderCell>
                    <TableHeaderCell>"Owner"</TableHeaderCell>
                </TableRow>
            </TableHeader>
            <TableBody>{body}</TableBody>
        </Table>
    }
    .into_any()
}

/// Loading state for [`TopicSubscriptionsTable`]: its header row over two placeholder rows.
#[component]
pub fn TopicSubscriptionsTableSkeleton() -> impl IntoView {
    view! {
        <TableSkeleton
            columns=vec![("Subscription", "140px"), ("Health", "56px"), ("Waiting", "120px"), ("Owner", "80px")]
            rows=2
        />
    }
}
