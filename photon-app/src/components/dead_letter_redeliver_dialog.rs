//! Redeliver confirm on the subscription page: send one dead-lettered event through its
//! handler again.

// `#[component]` writes each prop name into its generated builder docs, where
// clippy's `doc_markdown` flags snake_case names. Backticks can't be added there.
#![allow(clippy::doc_markdown)]

use leptos::prelude::*;
use orbital::components::{Body1, Caption1};
use orbital::primitives::{
    Button, ButtonAppearance, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface,
    DialogTitle, Flex, FlexGap,
};
use photon_backend::{DeadLetter, SubscriptionSummary};

use crate::components::{server_fn_error_bar, ActionNotice};
use crate::server::redeliver_event;

/// What redelivering does, and what it leaves alone.
#[must_use]
pub fn redeliver_text(sub: &SubscriptionSummary, letter: &DeadLetter) -> String {
    format!(
        "{name} handles event {id} (seq {seq}) once more, with its usual retries. Its checkpoint stays where it is. If the handler fails again, the event comes back to this list.",
        name = sub.subscription_name,
        id = letter.event_id,
        seq = letter.seq,
    )
}

/// Confirm before delivering a dead-lettered event to the subscription again.
#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos props are owned
pub fn DeadLetterRedeliverDialog(
    /// Open state.
    open: RwSignal<bool>,
    /// The subscription.
    sub: SubscriptionSummary,
    /// The dead letter picked from the table.
    letter: RwSignal<Option<DeadLetter>>,
    /// Called after the redelivery succeeds.
    on_done: Callback<ActionNotice>,
) -> impl IntoView {
    let id = StoredValue::new(sub.subscription_id.clone());
    let sub = StoredValue::new(sub);
    let action = Action::new(move |event_id: &String| {
        let id = id.get_value();
        let event_id = event_id.clone();
        async move {
            redeliver_event(event_id.clone(), id)
                .await
                .map(|()| event_id)
        }
    });
    let error = RwSignal::new(None::<ServerFnError>);
    Effect::new(move |_| match action.value().get() {
        Some(Ok(event_id)) => {
            error.set(None);
            open.set(false);
            on_done.run(ActionNotice::Redelivered(event_id));
        }
        Some(Err(e)) => error.set(Some(e)),
        None => {}
    });
    // A new pick clears the last pick's error.
    Effect::new(move |_| {
        letter.track();
        error.set(None);
    });
    let body = move || {
        letter.with(|l| {
            l.as_ref()
                .map_or_else(String::new, |l| sub.with_value(|s| redeliver_text(s, l)))
        })
    };

    view! {
        <Dialog open=open>
            <DialogSurface attr:data-testid="photon-dead-letter-redeliver-dialog">
                <DialogBody>
                    <DialogTitle>"Redeliver this event?"</DialogTitle>
                    <DialogContent>
                        <Flex vertical=true gap=FlexGap::Medium>
                            <Body1>{body}</Body1>
                            <Caption1>"Recorded with your name."</Caption1>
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
                            attr:data-testid="photon-dead-letter-redeliver-confirm"
                            on_click=Callback::new(move |_| {
                                if let Some(l) = letter.get_untracked() {
                                    action.dispatch(l.event_id);
                                }
                            })
                        >
                            "Redeliver"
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
    fn redeliver_names_the_event_and_keeps_the_checkpoint() {
        let sub = SubscriptionSummary {
            subscription_name: "mailer".into(),
            ..SubscriptionSummary::default()
        };
        let letter = DeadLetter {
            event_id: "ev-7".into(),
            seq: 7,
            ..DeadLetter::default()
        };
        assert_eq!(
            redeliver_text(&sub, &letter),
            "mailer handles event ev-7 (seq 7) once more, with its usual retries. Its checkpoint stays where it is. If the handler fails again, the event comes back to this list."
        );
    }
}
