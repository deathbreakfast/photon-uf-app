//! What a topic, subscription or event page shows when Photon doesn't know the name or id.

// `#[component]` writes each prop name into its generated builder docs, where
// clippy's `doc_markdown` flags snake_case names. Backticks can't be added there.
#![allow(clippy::doc_markdown)]

use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use leptos_router::NavigateOptions;
use orbital::components::{Body1, Card, CardContent, Subtitle1};
use orbital::primitives::{Button, ButtonAppearance, Flex, FlexAlign, FlexGap};

/// A card saying what's missing, a hint, and a button back to where to look.
///
/// Orbital's `EmptyState` takes only fixed text, and this title names what the reader asked
/// for, so the card lays out the same parts itself.
#[component]
pub fn NotFoundCard(
    /// "No topic called order.created".
    #[prop(into)]
    title: Signal<String>,
    /// What may have happened, or the name they likely meant.
    #[prop(into)]
    hint: Signal<String>,
    /// Button text: "Back to Topics".
    action: &'static str,
    /// Where the button goes.
    href: String,
) -> impl IntoView {
    let navigate = use_navigate();
    view! {
        <div data-testid="photon-not-found">
            <Card>
                <CardContent>
                    <Flex vertical=true gap=FlexGap::Medium align=FlexAlign::Center>
                        <div data-testid="photon-not-found-title">
                            <Subtitle1 block=true>{move || title.get()}</Subtitle1>
                        </div>
                        <div data-testid="photon-not-found-hint">
                            <Body1 block=true>{move || hint.get()}</Body1>
                        </div>
                        <Button
                            appearance=ButtonAppearance::Primary
                            attr:data-testid="photon-not-found-action"
                            on_click=Callback::new(move |_| navigate(&href, NavigateOptions::default()))
                        >
                            {action}
                        </Button>
                    </Flex>
                </CardContent>
            </Card>
        </div>
    }
}

/// The topic name `missing` most likely meant: one that differs only in case, else the
/// closest within two edits.
#[must_use]
pub fn closest_topic<'a>(missing: &str, names: &'a [String]) -> Option<&'a str> {
    let lower = missing.to_lowercase();
    names
        .iter()
        .filter(|n| n.as_str() != missing)
        .map(|n| (edit_distance(&n.to_lowercase(), &lower), n))
        .filter(|(d, _)| *d <= 2)
        .min_by_key(|(d, _)| *d)
        .map(|(_, n)| n.as_str())
}

/// Levenshtein distance over chars.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut row = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != *cb);
            row.push((prev[j] + cost).min(prev[j + 1] + 1).min(row[j] + 1));
        }
        prev = row;
    }
    prev[b.len()]
}

/// The topic page's hint: the likely name when there is one.
#[must_use]
pub fn topic_hint(missing: &str, names: &[String]) -> String {
    closest_topic(missing, names).map_or_else(
        || "Topic names are case-sensitive. Check the spelling, or find it in Topics.".into(),
        |near| format!("Topic names are case-sensitive: {near}, not {missing}."),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_names_the_close_topic() {
        let names = vec!["orders.created".to_string(), "users.signed_up".to_string()];
        assert_eq!(
            topic_hint("order.created", &names),
            "Topic names are case-sensitive: orders.created, not order.created."
        );
        assert_eq!(
            topic_hint("Orders.Created", &names),
            "Topic names are case-sensitive: orders.created, not Orders.Created."
        );
        assert_eq!(
            topic_hint("billing", &names),
            "Topic names are case-sensitive. Check the spelling, or find it in Topics."
        );
    }
}
