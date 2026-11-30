use leptos::prelude::*;
use orbital::components::SpacingSize;
use orbital::primitives::{Flex, Tab, TabList};
use uf_product::access::{AccessCard, ResourceRef};

const OVERVIEW: &str = "overview";
const EVENTS: &str = "events";
const ACCESS: &str = "access";

/// Overview, optional Events, and Access tabs for a topic or subscription page.
///
/// Every panel stays mounted once shown and the inactive ones are hidden, so switching tabs
/// keeps the overview's loaded data, the events' filters and the Access card's state instead
/// of rebuilding any of them. The Events panel mounts the first time it's opened, so the
/// page doesn't load events nobody looks at.
#[component]
pub fn ResourceTabs(
    /// The topic or subscription the Access tab shows.
    resource: ResourceRef,
    /// Events panel content; without it there is no Events tab.
    #[prop(optional)]
    events: Option<ChildrenFn>,
    /// Overview panel content.
    children: Children,
) -> impl IntoView {
    let selected = RwSignal::new(OVERVIEW.to_string());
    let has_events = events.is_some();
    let events_opened = RwSignal::new(false);
    Effect::new(move |_| {
        if selected.get() == EVENTS && !events_opened.get_untracked() {
            events_opened.set(true);
        }
    });

    view! {
        <Flex vertical=true gap=SpacingSize::Size160.flex_gap()>
            <div data-testid="photon-resource-tabs">
                <TabList selected_value=selected>
                    <Tab value=OVERVIEW>"Overview"</Tab>
                    {has_events.then(|| view! { <Tab value=EVENTS>"Events"</Tab> })}
                    <Tab value=ACCESS>"Access"</Tab>
                </TabList>
            </div>
            <div data-testid="photon-overview-panel" hidden=move || selected.get() != OVERVIEW>
                {children()}
            </div>
            {events.map(|events| view! {
                <div data-testid="photon-events-panel" hidden=move || selected.get() != EVENTS>
                    {move || events_opened.get().then(|| events())}
                </div>
            })}
            <div data-testid="photon-access-panel" hidden=move || selected.get() != ACCESS>
                <AccessCard resource=resource />
            </div>
        </Flex>
    }
}
