//! Shared Err path for Photon page Resources: toast permission denials, then a `MessageBar`
//! with the error in plain words from [`crate::errors`].

use leptos::prelude::*;
use orbital::primitives::{MessageBar, MessageBarBody, MessageBarIntent, MessageBarTitle};
use uf_product::access::AccessDenied;
use uf_product::services::report_server_fn_error;

use crate::errors::{friendly_action_error, friendly_error};
use crate::permissions::denied_resource;

/// An error `MessageBar` with a title and a sentence.
fn error_bar(title: String, detail: String) -> AnyView {
    view! {
        <MessageBar intent=MessageBarIntent::Error attr:data-testid="photon-error-bar">
            <MessageBarBody>
                <MessageBarTitle>{title}</MessageBarTitle>
                {detail}
            </MessageBarBody>
        </MessageBar>
    }
    .into_any()
}

/// Report permission failures to the toast bus and render the error in plain words.
pub fn server_fn_error_bar(error: &ServerFnError) -> AnyView {
    report_server_fn_error(error);
    let (title, detail) = friendly_error(error);
    error_bar(title, detail)
}

/// [`server_fn_error_bar`] for an action the reader tried: a denial reads "You can't
/// `verb` warehouse".
pub fn server_fn_action_error_bar(error: &ServerFnError, verb: &str) -> AnyView {
    report_server_fn_error(error);
    let (title, detail) = friendly_action_error(error, Some(verb), &[]);
    error_bar(title, detail)
}

/// [`AccessDenied`] when the error is a missing action on a topic or subscription, otherwise
/// [`server_fn_error_bar`].
///
/// `purpose` says what the action would let the reader do here ("see this topic's events").
pub fn server_fn_error_or_denied(error: &ServerFnError, purpose: &str) -> AnyView {
    match denied_resource(&error.to_string()) {
        Some((resource, action)) => view! {
            <AccessDenied resource=resource action=action purpose=purpose.to_string() />
        }
        .into_any(),
        None => server_fn_error_bar(error),
    }
}
