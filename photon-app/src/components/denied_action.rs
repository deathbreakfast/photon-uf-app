//! A denied action button that renders only after hydration.

// `#[component]` writes each prop name into its generated builder docs, where
// clippy's `doc_markdown` flags snake_case names. Backticks can't be added there.
#![allow(clippy::doc_markdown)]

use leptos::prelude::*;
use uf_product::access::{DeniedActionButton, ResourceRef};

/// [`DeniedActionButton`] for an action the reader lacks, rendered once the page has
/// hydrated.
///
/// Its tooltip portals to the body on the client only and reads an owners resource the
/// server never sends, so hydrating it breaks the page. Rendering it after hydration makes
/// that resource fetch like any created after client navigation.
#[component]
pub fn DeniedAction(
    /// The resource.
    resource: ResourceRef,
    /// The missing action, such as `"Run"`.
    action: &'static str,
    /// The button's text.
    label: &'static str,
) -> impl IntoView {
    let mounted = RwSignal::new(false);
    // Effects run only in the browser, after hydration.
    Effect::new(move |_| mounted.set(true));
    let resource = StoredValue::new(resource);
    move || {
        mounted.get().then(|| {
            crate::hydration::forget_server_resources();
            view! { <DeniedActionButton resource=resource.get_value() action=action label=label /> }
        })
    }
}
