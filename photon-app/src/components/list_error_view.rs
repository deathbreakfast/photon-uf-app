//! What a list page shows when its rows didn't load, and the helpers its table fetchers share.
//!
//! Each list is a DataTable on a server source. A failed fetch lands in the table's
//! `DataTableErrorView` slot, which holds a [`ListErrorView`]; the toolbar, search and
//! filters stay where they were, so Try again reloads with them.

// `#[component]` writes each prop name into its generated builder docs, where
// clippy's `doc_markdown` flags snake_case names. Backticks can't be added there.
#![allow(clippy::doc_markdown)]

use leptos::prelude::*;
use orbital::primitives::{
    use_data_table_table_state, Button, ButtonAppearance, DataRecord, DataValue, MessageBar,
    MessageBarActions, MessageBarBody, MessageBarIntent, MessageBarLayout, MessageBarTitle,
};
use orbital_paging::{Page, PageRequest};
use uf_product::services::report_server_fn_error;

use crate::components::server_fn_error_or_denied;
use crate::errors::{error_class, friendly_error, ErrorClass, LIST_STORE_DOWN_DETAIL};
use crate::permissions::denied_resource;

/// "Couldn't load subscriptions" and why, with Try again. Mount it inside a
/// `<DataTableErrorView slot>`; it reads the table's load error and retries through the
/// table, so the page's filters stay as they were.
#[component]
pub fn ListErrorView(
    /// What the list holds, lower case: "subscriptions", "topics", "events".
    what: &'static str,
    /// When set, a permission denial shows the access-denied card for this purpose ("see
    /// this topic's events") instead of the load error.
    #[prop(optional)]
    denied_purpose: Option<&'static str>,
) -> impl IntoView {
    let state = use_data_table_table_state();
    move || {
        let detail = state.load_error().unwrap_or_default();
        if let Some(purpose) = denied_purpose {
            if denied_resource(&detail).is_some() {
                return server_fn_error_or_denied(&ServerFnError::new(detail), purpose);
            }
        }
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
                            on_click=Callback::new(move |_| state.retry_load())
                        >
                            "Try again"
                        </Button>
                    </MessageBarActions>
                </MessageBar>
            </div>
        }
        .into_any()
    }
}

/// The error a fetcher returns for a failed load: reported once, with the plain-words detail
/// the error view shows. A permission denial keeps its text so [`ListErrorView`] can tell.
#[must_use]
pub fn list_fetch_error(error: &ServerFnError) -> ServerFnError {
    report_server_fn_error(error);
    if denied_resource(&error.to_string()).is_some() {
        return ServerFnError::new(error.to_string());
    }
    let detail = if error_class(error) == ErrorClass::StoreDown {
        LIST_STORE_DOWN_DETAIL.to_string()
    } else {
        friendly_error(error).1
    };
    ServerFnError::new(detail)
}

/// The quick-search words of a request, lower case.
#[must_use]
pub fn search_words(request: &PageRequest) -> Vec<String> {
    request
        .quick_search
        .as_deref()
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_lowercase)
        .collect()
}

/// Whether every search word appears in one of the record's `fields`.
#[must_use]
pub fn record_matches(record: &DataRecord, fields: &[&str], words: &[String]) -> bool {
    let cells: Vec<String> = fields
        .iter()
        .filter_map(|f| record.get(f))
        .map(|v| DataValue::display_string(v).to_lowercase())
        .collect();
    words
        .iter()
        .all(|w| cells.iter().any(|cell| cell.contains(w)))
}

/// Every record as the one page of a list that doesn't page.
#[must_use]
pub const fn single_page(items: Vec<DataRecord>) -> Page<DataRecord> {
    Page {
        total_count: Some(items.len() as u64),
        items,
        has_more: false,
        next_request_offset: None,
        next_cursor: None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn record(name: &str, owner: &str) -> DataRecord {
        DataRecord::from_text_map(
            name,
            HashMap::from([
                ("name".to_string(), name.to_string()),
                ("owner".to_string(), owner.to_string()),
            ]),
        )
    }

    #[test]
    fn every_word_must_match_some_field() {
        let rec = record("orders:warehouse", "Platform");
        let words = |q: &str| {
            search_words(&PageRequest {
                quick_search: Some(q.into()),
                ..PageRequest::default()
            })
        };
        assert!(record_matches(
            &rec,
            &["name", "owner"],
            &words("WAREHOUSE plat")
        ));
        assert!(!record_matches(
            &rec,
            &["name", "owner"],
            &words("warehouse billing")
        ));
        assert!(record_matches(&rec, &["name"], &[]));
    }

    #[test]
    fn a_page_of_everything_has_no_more() {
        let page = single_page(vec![record("a", "x"), record("b", "y")]);
        assert!(!page.has_more);
        assert_eq!(page.total_count, Some(2));
    }
}
