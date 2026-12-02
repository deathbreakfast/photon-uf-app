//! Publish a test event: an optional key and a JSON payload, sent as the viewer.

// `#[component]` writes each prop name into its generated builder docs, where
// clippy's `doc_markdown` flags snake_case names. Backticks can't be added there.
#![allow(clippy::doc_markdown)]

use leptos::prelude::*;
use orbital::components::{Body1, Caption1};
use orbital::primitives::{
    Button, ButtonAppearance, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface,
    DialogTitle, Field, Flex, FlexGap, Input, InputBind, Textarea, TextareaAppearance,
    TextareaBind,
};

use crate::components::server_fn_error_bar;
use crate::server::publish_test_event;

/// Who receives a test event.
#[must_use]
pub fn publish_text(topic_name: &str) -> String {
    format!(
        "Every subscription on {topic_name} receives this event, published as you. Use a payload its handlers expect."
    )
}

/// The Publish test event form for one topic.
#[component]
pub fn PublishTestDialog(
    /// Open state.
    open: RwSignal<bool>,
    /// The topic.
    #[prop(into)]
    topic_name: String,
    /// Called with the new event's id after it is published.
    on_published: Callback<String>,
) -> impl IntoView {
    let topic = StoredValue::new(topic_name.clone());
    let key = RwSignal::new(String::new());
    let payload = RwSignal::new("{}".to_string());
    let action = Action::new(move |(k, p): &(String, String)| {
        let topic = topic.get_value();
        let k = (!k.trim().is_empty()).then(|| k.clone());
        let p = p.clone();
        async move { publish_test_event(topic, k, p).await }
    });
    let error = RwSignal::new(None::<ServerFnError>);
    Effect::new(move |_| match action.value().get() {
        Some(Ok(event_id)) => {
            error.set(None);
            open.set(false);
            on_published.run(event_id);
        }
        Some(Err(e)) => error.set(Some(e)),
        None => {}
    });

    view! {
        <Dialog open=open>
            <DialogSurface attr:data-testid="photon-publish-dialog">
                <DialogBody>
                    <DialogTitle>"Publish a test event"</DialogTitle>
                    <DialogContent>
                        <Flex vertical=true gap=FlexGap::Medium>
                            <Body1>{publish_text(&topic_name)}</Body1>
                            <Field label="Key (optional)">
                                <div data-testid="photon-publish-key">
                                    <Input bind=InputBind::new(key) />
                                </div>
                            </Field>
                            <Field label="Payload (a JSON object)">
                                <div data-testid="photon-publish-payload">
                                    <Textarea
                                        bind=TextareaBind::new(payload)
                                        appearance=TextareaAppearance {
                                            rows: Signal::stored(Some(6)),
                                            ..Default::default()
                                        }
                                    />
                                </div>
                            </Field>
                            <Caption1>"The event is stored like any other and shows on the events page."</Caption1>
                            {move || error.get().map(|e| server_fn_error_bar(&e))}
                        </Flex>
                    </DialogContent>
                    <DialogActions>
                        <Button appearance=ButtonAppearance::Secondary on_click=Callback::new(move |_| open.set(false))>
                            "Cancel"
                        </Button>
                        <Button
                            appearance=ButtonAppearance::Primary
                            loading=action.pending()
                            attr:data-testid="photon-publish-confirm"
                            on_click=Callback::new(move |_| {
                                action.dispatch((key.get_untracked(), payload.get_untracked()));
                            })
                        >
                            "Publish"
                        </Button>
                    </DialogActions>
                </DialogBody>
            </DialogSurface>
        </Dialog>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publish_says_who_receives_it() {
        assert_eq!(
            publish_text("orders.created"),
            "Every subscription on orders.created receives this event, published as you. Use a payload its handlers expect."
        );
    }
}
