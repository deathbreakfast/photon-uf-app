//! What a list page shows when its rows didn't load: the failure in plain words and Try again.

// `#[component]` writes each prop name into its generated builder docs, where
// clippy's `doc_markdown` flags snake_case names. Backticks can't be added there.
#![allow(clippy::doc_markdown)]

use leptos::prelude::*;
use orbital::primitives::{
    Button, ButtonAppearance, MessageBar, MessageBarActions, MessageBarBody, MessageBarIntent,
    MessageBarLayout, MessageBarTitle,
};
use uf_product::services::report_server_fn_error;

use crate::errors::{error_class, friendly_error, ErrorClass, LIST_STORE_DOWN_DETAIL};

/// "Couldn't load subscriptions" and why, with Try again. The page's filters live outside the
/// list (in the URL or signals), so they stay as they were when the list loads again.
#[component]
#[allow(clippy::needless_pass_by_value)] // component props are owned
pub fn ListLoadError(
    /// What the list holds, lower case: "subscriptions", "topics", "events".
    what: &'static str,
    /// The load error.
    error: ServerFnError,
    /// Loads the list again.
    on_retry: Callback<()>,
) -> impl IntoView {
    report_server_fn_error(&error);
    let detail = if error_class(&error) == ErrorClass::StoreDown {
        LIST_STORE_DOWN_DETAIL.to_string()
    } else {
        friendly_error(&error).1
    };
    view! {
        <div data-testid="photon-list-error">
            <MessageBar intent=MessageBarIntent::Error layout=MessageBarLayout::Multiline>
                <MessageBarBody>
                    <MessageBarTitle>{format!("Couldn't load {what}")}</MessageBarTitle>
                    {detail}
                </MessageBarBody>
                <MessageBarActions>
                    <Button
                        appearance=ButtonAppearance::Secondary
                        attr:data-testid="photon-list-error-retry"
                        on_click=Callback::new(move |_| on_retry.run(()))
                    >
                        "Try again"
                    </Button>
                </MessageBarActions>
            </MessageBar>
        </div>
    }
}
