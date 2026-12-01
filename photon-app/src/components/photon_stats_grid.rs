//! Dashboard stats grid: events in 24 hours, topics, subscriptions and how many need attention.

use leptos::prelude::*;
use orbital::components::{AutoGrid, SpacingSize, StatCard, StatCardVariant};

use crate::server::DashboardStats;

/// Renders the four stat cards on the Photon dashboard. Need attention turns to the warning
/// colour when any subscription is Failing or Stalled.
///
/// Uses `AutoGrid` so the cards reflow responsively based on available width (two to a row
/// on a phone). Does **not** apply outer margin -- use `Flex` with `SpacingSize` at the
/// call site to control vertical spacing.
#[component]
#[allow(clippy::needless_pass_by_value)]
pub fn PhotonStatsGrid(
    /// Dashboard statistics to display.
    stats: DashboardStats,
) -> impl IntoView {
    let events = stats.event_count_24h.to_string();
    let topics = stats.topic_count.to_string();
    let subs = stats.subscription_count.to_string();
    let attention = stats.need_attention.to_string();
    let attention_variant = if stats.need_attention > 0 {
        StatCardVariant::Warning
    } else {
        StatCardVariant::Default
    };

    view! {
        <div data-testid="photon-stats">
            <AutoGrid min="150px" gap=SpacingSize::Size160>
                <StatCard label="Events in 24 h" value=events icon=icondata::AiHistoryOutlined attr:data-testid="photon-stat-events" />
                <StatCard label="Topics" value=topics icon=icondata::AiBellOutlined />
                <StatCard label="Subscriptions" value=subs icon=icondata::AiUnorderedListOutlined />
                <StatCard
                    label="Need attention"
                    value=attention
                    icon=icondata::AiWarningOutlined
                    variant=attention_variant
                    attr:data-testid="photon-stat-attention"
                />
            </AutoGrid>
        </div>
    }
}
