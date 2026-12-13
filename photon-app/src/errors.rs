//! Server errors as a title and a sentence for the screen.
//!
//! Server functions fail with [`ServerFnError`] strings built for logs ("Failed to load admin
//! snapshot: …", `permission_denied::photon_subscription.orders:warehouse.Run`). Pages never
//! show those. [`friendly_error`] sorts each error into a class and returns what the reader
//! should know and do, so every page words the same failure the same way:
//!
//! | Class | Title |
//! |---|---|
//! | Event store down | "Photon can't read its event store" |
//! | Photon not wired on the host | "Photon isn't set up on this host" |
//! | Permission denied | "You can't replay warehouse" |
//! | Someone acted first | "Kenji Watanabe paused warehouse a moment ago" |
//! | Name too long | "That name is too long" |
//!
//! Anything else gets a generic title and a sentence that never repeats the server's text.

use leptos::prelude::ServerFnError;

use crate::permissions::{denied_resource, PHOTON_SUBSCRIPTION_KIND};

/// Marker a server function puts at the start of its error when the action is already done:
/// `stale::{verb}::{name}::{by}`, such as `stale::paused::warehouse::kenji`.
pub const STALE_PREFIX: &str = "stale::";

/// The error a server function returns when someone already did what the reader asked, such
/// as pausing a subscription that `by` paused a moment ago.
#[must_use]
pub fn stale_error(verb: &str, name: &str, by: &str) -> ServerFnError {
    ServerFnError::new(format!("{STALE_PREFIX}{verb}::{name}::{by}"))
}

/// The detail under every event-store failure.
pub const STORE_DOWN_DETAIL: &str =
    "Events are still published and handled. This page can't show them right now. Try again in a minute.";

/// A failed list load's sentence when the event store didn't answer.
pub const LIST_STORE_DOWN_DETAIL: &str = "Photon's event store didn't answer. Events are still being published and handled; this page just can't read them right now.";

/// What kind of failure an error is, for callers that word one class differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorClass {
    /// Photon couldn't read or write its event store.
    StoreDown,
    /// The host app doesn't run Photon.
    NotWired,
    /// The reader lacks an action on a topic or subscription.
    Denied,
    /// Someone already did what the reader asked.
    Stale,
    /// The reader typed something Photon can't take.
    Input,
    /// The session ended.
    SignedOut,
    /// The browser couldn't reach the server.
    Unreachable,
    /// Anything else.
    Other,
}

/// The server's own text, without Leptos' "error running server function" wrapper.
const fn message(error: &ServerFnError) -> Option<&str> {
    match error {
        ServerFnError::ServerError(m) => Some(m.as_str()),
        _ => None,
    }
}

/// Strips an operation prefix the server functions add ("get events: ", "redeliver: ").
fn without_operation(message: &str) -> &str {
    const OPERATIONS: [&str; 14] = [
        "get events: ",
        "get topic: ",
        "get subscription: ",
        "get waiting events: ",
        "get dead letters: ",
        "publish test event: ",
        "get reveal log: ",
        "reveal personal fields: ",
        "redeliver: ",
        "pause subscription: ",
        "resume subscription: ",
        "skip subscription: ",
        "replay subscription: ",
        "retry subscription: ",
    ];
    OPERATIONS
        .iter()
        .find_map(|op| message.strip_prefix(op))
        .unwrap_or(message)
}

/// Messages the server writes for the reader: search and replay checks, the reveal form, and
/// the test-event form.
const INPUT_MESSAGES: [&str; 17] = [
    "Pick both days",
    "Dates must look like",
    "The first day must",
    "A custom range can cover",
    "Search text is too long",
    "Replay sequence number",
    "Replay time",
    "Unknown replay start",
    "say why you need them",
    "keep the details under",
    "this event's payload has expired",
    "no such event",
    "Photon event id is required",
    "Payload isn't valid JSON",
    "Payload must be a JSON object",
    "Payload is over the",
    "Key is too long or holds control characters",
];

/// Which class `error` falls in.
#[must_use]
pub fn error_class(error: &ServerFnError) -> ErrorClass {
    let Some(raw) = message(error) else {
        return match error {
            ServerFnError::Request(_) | ServerFnError::Response(_) => ErrorClass::Unreachable,
            _ => ErrorClass::Other,
        };
    };
    let msg = without_operation(raw);
    if msg.starts_with(STALE_PREFIX) {
        ErrorClass::Stale
    } else if raw.contains("permission_denied::") {
        ErrorClass::Denied
    } else if msg.starts_with("Photon not in request context") {
        ErrorClass::NotWired
    } else if msg.starts_with("Failed to ") {
        ErrorClass::StoreDown
    } else if msg.starts_with("Authentication required") {
        ErrorClass::SignedOut
    } else if (msg.ends_with("is too long") && msg.starts_with("Photon "))
        || INPUT_MESSAGES.iter().any(|m| msg.starts_with(m))
    {
        ErrorClass::Input
    } else {
        ErrorClass::Other
    }
}

/// A topic or subscription as the reader knows it: the topic name, or the handler part of a
/// subscription id (`orders:warehouse` reads as warehouse).
fn display_name(kind: &str, id: &str) -> String {
    if kind == PHOTON_SUBSCRIPTION_KIND {
        id.rsplit(':').next().unwrap_or(id).to_string()
    } else {
        id.to_string()
    }
}

/// The role that grants `action`, as the Access card names it.
fn role_for(action: &str) -> &'static str {
    match action {
        "Run" => "Can run",
        "Edit" => "Can edit",
        "View" => "Can view",
        _ => "Owner",
    }
}

/// What the reader tried, for a title when the caller didn't say.
fn verb_for(action: &str) -> &'static str {
    match action {
        "Run" => "run",
        "Edit" => "change",
        "View" => "see",
        _ => "manage",
    }
}

/// "Warehouse and Photon admins", "A, B and C".
fn and_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Capitalizes the first letter and ends with a period.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let mut out = chars.next().map_or_else(String::new, |c| {
        c.to_uppercase().chain(chars).collect::<String>()
    });
    if !out.ends_with(['.', '?', '!']) {
        out.push('.');
    }
    out
}

/// The title and the sentence to show for `error`.
///
/// No server text reaches the screen except the checks written for the reader ("Dates must
/// look like 2026-11-24"). A permission denial names the role it needs; use
/// [`friendly_action_error`] when the caller knows the action and the owners.
#[must_use]
pub fn friendly_error(error: &ServerFnError) -> (String, String) {
    friendly_action_error(error, None, &[])
}

/// [`friendly_error`] for an action: `verb` ("replay", "pause") goes in a denial's title, and
/// `owners` follow the role it needs ("Owners: Warehouse and Photon admins.").
#[must_use]
pub fn friendly_action_error(
    error: &ServerFnError,
    verb: Option<&str>,
    owners: &[String],
) -> (String, String) {
    let raw = message(error).unwrap_or_default();
    let msg = without_operation(raw);
    match error_class(error) {
        ErrorClass::StoreDown => (
            "Photon can't read its event store".into(),
            STORE_DOWN_DETAIL.into(),
        ),
        ErrorClass::NotWired => (
            "Photon isn't set up on this host".into(),
            "The host app doesn't run Photon, so there is nothing to show. Whoever runs this deployment can turn it on.".into(),
        ),
        ErrorClass::Denied => {
            let Some((resource, action)) = denied_resource(raw) else {
                return (
                    "You don't have access to this".into(),
                    "Ask an owner for access.".into(),
                );
            };
            let name = display_name(&resource.kind, &resource.id);
            let verb = verb.unwrap_or_else(|| verb_for(&action));
            let role = role_for(&action);
            let detail = if owners.is_empty() {
                format!("That needs {role} on {name}.")
            } else {
                format!("That needs {role} on {name}. Owners: {}.", and_list(owners))
            };
            (format!("You can't {verb} {name}"), detail)
        }
        ErrorClass::Stale => {
            let rest = msg.strip_prefix(STALE_PREFIX).unwrap_or_default();
            let mut parts = rest.splitn(3, "::");
            let verb = parts.next().unwrap_or("changed");
            let name = parts.next().unwrap_or("it");
            let by = parts.next().filter(|b| !b.is_empty()).unwrap_or("Someone");
            (
                format!("{by} {verb} {name} a moment ago"),
                "Reload to see its current state.".into(),
            )
        }
        ErrorClass::Input if msg.ends_with("is too long") && msg.starts_with("Photon ") => (
            "That name is too long".into(),
            format!(
                "Topic names, subscription ids and event ids are at most {} characters. Check the address and try again.",
                photon_backend::MAX_PHOTON_ID_CHARS
            ),
        ),
        ErrorClass::Input => ("Check what you entered".into(), sentence(msg)),
        ErrorClass::SignedOut => (
            "Your session has ended".into(),
            "Sign in again to carry on.".into(),
        ),
        ErrorClass::Unreachable => (
            "Photon didn't answer".into(),
            "Check your connection, then try again.".into(),
        ),
        ErrorClass::Other => (
            "Something went wrong".into(),
            "Photon couldn't finish that. Try again in a minute.".into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(m: &str) -> ServerFnError {
        ServerFnError::new(m)
    }

    fn assert_clean((title, detail): &(String, String), raw: &str) {
        for text in [title, detail] {
            assert!(!text.contains("error running server function"), "{text}");
            assert!(!text.contains("::"), "{text}");
            assert!(
                !text.contains(raw) || raw.len() < 12,
                "{text} repeats {raw}"
            );
        }
    }

    #[test]
    fn store_down_reads_as_a_sentence() {
        let raw = "Failed to load admin snapshot: connection refused";
        let out = friendly_error(&err(raw));
        assert_eq!(out.0, "Photon can't read its event store");
        assert_eq!(out.1, STORE_DOWN_DETAIL);
        assert_clean(&out, raw);
        assert_eq!(error_class(&err(raw)), ErrorClass::StoreDown);
    }

    #[test]
    fn missing_photon_says_the_host_does_not_run_it() {
        let out = friendly_error(&err("Photon not in request context"));
        assert_eq!(out.0, "Photon isn't set up on this host");
        assert!(out.1.starts_with("The host app doesn't run Photon"));
    }

    #[test]
    fn denial_names_the_role_and_the_owners() {
        let raw = "permission_denied::photon_subscription.orders:warehouse.Run";
        let out = friendly_action_error(
            &err(raw),
            Some("replay"),
            &["Warehouse".into(), "Photon admins".into()],
        );
        assert_eq!(out.0, "You can't replay warehouse");
        assert_eq!(
            out.1,
            "That needs Can run on warehouse. Owners: Warehouse and Photon admins."
        );
        assert_clean(&out, raw);
    }

    #[test]
    fn denial_without_a_verb_uses_the_action() {
        let out = friendly_error(&err("permission_denied::photon_topic.orders.created.View"));
        assert_eq!(out.0, "You can't see orders.created");
        assert_eq!(out.1, "That needs Can view on orders.created.");
    }

    #[test]
    fn stale_names_who_acted() {
        let out = friendly_error(&stale_error("paused", "warehouse", "Kenji Watanabe"));
        assert_eq!(out.0, "Kenji Watanabe paused warehouse a moment ago");
        assert_eq!(out.1, "Reload to see its current state.");
    }

    #[test]
    fn long_names_say_the_limit() {
        let out = friendly_error(&err("get topic: Photon topic name is too long"));
        assert_eq!(out.0, "That name is too long");
        assert!(out.1.contains("256 characters"));
    }

    #[test]
    fn reader_checks_pass_through_as_sentences() {
        let out = friendly_error(&err("get events: Dates must look like 2026-11-24"));
        assert_eq!(out.0, "Check what you entered");
        assert_eq!(out.1, "Dates must look like 2026-11-24.");
        let out = friendly_error(&err("reveal personal fields: say why you need them"));
        assert_eq!(out.1, "Say why you need them.");
        let out = friendly_error(&err("Payload must be a JSON object"));
        assert_eq!(out.0, "Check what you entered");
        assert_eq!(out.1, "Payload must be a JSON object.");
    }

    #[test]
    fn unknown_errors_never_repeat_the_server_text() {
        let raw = "surreal: query failed at line 3";
        let out = friendly_error(&err(raw));
        assert_eq!(out.0, "Something went wrong");
        assert_clean(&out, raw);
        let out = friendly_error(&ServerFnError::Request("fetch failed".into()));
        assert_eq!(out.0, "Photon didn't answer");
    }
}
