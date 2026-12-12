//! Dead letters card: deliveries a subscription gave up on, newest first, with Redeliver.

// `#[component]` writes each prop name into its generated builder docs, where
// clippy's `doc_markdown` flags snake_case names. Backticks can't be added there.
#![allow(clippy::doc_markdown)]

use leptos::prelude::*;
use orbital::components::{
    Caption1, Card, CardContent, CardHeader, CardHeaderDescription, EmptyState, Subtitle2,
};
use orbital::primitives::{
    Button, ButtonAppearance, Flex, FlexGap, Link, Table, TableBody, TableCell, TableHeader,
    TableHeaderCell, TableRow, Timestamp,
};
use photon_backend::DeadLetter;
use uf_product::access::ResourceRef;

use crate::components::skeletons::TableSkeleton;
use crate::components::DeniedAction;

/// Column headers and skeleton widths, in table order (the Redeliver column has no header).
const COLUMNS: [(&str, &str); 5] = [
    ("Event ID", "96px"),
    ("Seq", "32px"),
    ("Error", "220px"),
    ("Attempt", "32px"),
    ("Failed at", "160px"),
];

fn card(body: AnyView) -> impl IntoView {
    view! {
        <div data-testid="photon-dead-letters">
            <Card>
                <CardHeader>
                    <Subtitle2>"Dead letters"</Subtitle2>
                    <CardHeaderDescription slot>
                        <Caption1>"Events this subscription gave up on after its retries, newest first. This node keeps them in memory since it started."</Caption1>
                    </CardHeaderDescription>
                </CardHeader>
                <CardContent>{body}</CardContent>
            </Card>
        </div>
    }
}

/// The dead letters table. Readers with Edit get Redeliver on each row; readers without it
/// see one disabled Redeliver with a way to ask for access.
#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos props are owned
pub fn DeadLettersCard(
    /// Dead-lettered deliveries, newest first.
    letters: Vec<DeadLetter>,
    /// The subscription, for the denied button.
    resource: ResourceRef,
    /// The viewer holds Edit (Redeliver).
    can_edit: bool,
    /// Redeliver pressed on a row.
    on_redeliver: Callback<DeadLetter>,
) -> impl IntoView {
    if letters.is_empty() {
        return card(
            view! {
                <div data-testid="photon-dead-letters-empty">
                    <EmptyState message="No dead letters" description="Nothing has failed past its retries on this node." />
                </div>
            }
            .into_any(),
        );
    }
    let denied = (!can_edit).then(|| {
        view! {
            <div data-testid="photon-dead-letters-redeliver-denied">
                <DeniedAction resource=resource action="Edit" label="Redeliver" />
            </div>
        }
    });
    let rows = letters
        .into_iter()
        .map(|l| {
            let href = photon_backend::photon_event_path(&l.event_id);
            let redeliver = can_edit.then(|| {
                let letter = l.clone();
                view! {
                    <Button
                        appearance=ButtonAppearance::Secondary
                        attr:data-testid="photon-dead-letter-redeliver"
                        on_click=Callback::new(move |_| on_redeliver.run(letter.clone()))
                    >
                        "Redeliver"
                    </Button>
                }
            });
            view! {
                <TableRow attr:data-testid="photon-dead-letter-row">
                    <TableCell><Link href=href>{l.event_id}</Link></TableCell>
                    <TableCell>{l.seq}</TableCell>
                    <TableCell>{l.error}</TableCell>
                    <TableCell>{l.attempt}</TableCell>
                    <TableCell><Timestamp value=l.recorded_at /></TableCell>
                    <TableCell>{redeliver}</TableCell>
                </TableRow>
            }
        })
        .collect_view();
    card(
        view! {
            <Flex vertical=true gap=FlexGap::Small>
                <Table>
                    <TableHeader>
                        <TableRow>
                            {COLUMNS.iter().map(|(label, _)| view! { <TableHeaderCell>{*label}</TableHeaderCell> }).collect_view()}
                            <TableHeaderCell>""</TableHeaderCell>
                        </TableRow>
                    </TableHeader>
                    <TableBody>{rows}</TableBody>
                </Table>
                {denied}
            </Flex>
        }
        .into_any(),
    )
}

/// [`DeadLettersCard`] while loading: heading and real column headers over placeholder rows.
#[component]
pub fn DeadLettersCardSkeleton() -> impl IntoView {
    card(view! { <TableSkeleton columns=COLUMNS.to_vec() /> }.into_any())
}

/// The card's body for a failed load, under the same heading.
pub fn dead_letters_error(body: AnyView) -> impl IntoView {
    card(body)
}
