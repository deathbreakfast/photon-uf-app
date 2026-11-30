//! Schema card for the topic page: the payload's fields with their type, whether they're
//! required, the Personal mark and the field's note, plus the raw JSON to view or copy.

// `#[component]` writes each prop name into its generated builder docs, where
// clippy's `doc_markdown` flags snake_case names. Backticks can't be added there.
#![allow(clippy::doc_markdown)]

use leptos::prelude::*;
use orbital::components::{Body1, Card, CardContent, CardHeader, CardHeaderAction, Subtitle2};
use orbital::primitives::{
    Badge, BadgeAppearance, BadgeColor, Button, ButtonAppearance, ButtonSize, Code, CopyButton,
    Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Flex, FlexGap,
    Table, TableBody, TableCell, TableHeader, TableHeaderCell, TableRow,
};

use crate::components::skeletons::TableSkeleton;
use crate::server::SchemaField;

/// Shown where the schema doesn't say.
const UNSTATED: &str = "\u{2014}";

/// The schema JSON pretty-printed, or as stored when it doesn't parse.
#[must_use]
pub fn pretty_schema(schema_json: &str) -> String {
    serde_json::from_str::<serde_json::Value>(schema_json)
        .ok()
        .and_then(|v| serde_json::to_string_pretty(&v).ok())
        .unwrap_or_else(|| schema_json.to_string())
}

fn field_row(field: SchemaField) -> impl IntoView {
    let required = match field.required {
        Some(true) => "Required",
        Some(false) => "Optional",
        None => UNSTATED,
    };
    let testid = format!("photon-schema-field-{}", field.name);
    view! {
        <TableRow attr:data-testid=testid>
            <TableCell><Code text=field.name /></TableCell>
            <TableCell>{field.type_words.unwrap_or_else(|| UNSTATED.to_string())}</TableCell>
            <TableCell>{required}</TableCell>
            <TableCell>
                {field.personal.then(|| view! {
                    <Badge appearance=BadgeAppearance::Tint color=BadgeColor::Warning attr:data-testid="photon-schema-personal">
                        "Personal"
                    </Badge>
                })}
            </TableCell>
            <TableCell>{field.note.unwrap_or_default()}</TableCell>
        </TableRow>
    }
}

/// The card's heading with View JSON and Copy JSON.
#[component]
fn SchemaHeader(
    /// Pretty-printed schema; the buttons are left out while it loads.
    #[prop(optional)]
    json: Option<String>,
    /// Opens the JSON dialog.
    #[prop(optional)]
    open: Option<RwSignal<bool>>,
) -> impl IntoView {
    view! {
        <CardHeader>
            <Subtitle2>"Schema"</Subtitle2>
            <CardHeaderAction slot>
                {json.zip(open).map(|(json, open)| view! {
                    <Flex gap=FlexGap::Small>
                        <Button
                            appearance=ButtonAppearance::Secondary
                            size=ButtonSize::Small
                            on_click=Callback::new(move |_| open.set(true))
                            attr:data-testid="photon-schema-view-json"
                        >
                            "View JSON"
                        </Button>
                        <CopyButton text=json label="Copy JSON" />
                    </Flex>
                })}
            </CardHeaderAction>
        </CardHeader>
    }
}

/// The topic's schema as a Field / Type / Required / Personal / Note table, with View JSON
/// (pretty-printed in a dialog) and Copy JSON.
#[component]
#[allow(clippy::needless_pass_by_value)] // Leptos props are owned
pub fn TopicSchemaCard(
    /// The topic's stored schema JSON.
    schema_json: String,
) -> impl IntoView {
    let fields = photon_backend::schema_fields(&schema_json);
    let json = pretty_schema(&schema_json);
    let dialog_json = json.clone();
    let open = RwSignal::new(false);
    let (style_sheet, class_names) = turf::inline_style_sheet_values! {
        .Table { width: 100%; }
    };

    view! {
        <style>{style_sheet}</style>
        <div data-testid="photon-topic-schema">
            <Card>
                <SchemaHeader json=json open=open />
                <CardContent>
                    {if fields.is_empty() {
                        view! { <Body1 block=true>"This topic's schema lists no fields."</Body1> }.into_any()
                    } else {
                        view! {
                            <Table class=class_names.table>
                                <TableHeader>
                                    <TableRow>
                                        <TableHeaderCell>"Field"</TableHeaderCell>
                                        <TableHeaderCell>"Type"</TableHeaderCell>
                                        <TableHeaderCell>"Required"</TableHeaderCell>
                                        <TableHeaderCell>"Personal"</TableHeaderCell>
                                        <TableHeaderCell>"Note"</TableHeaderCell>
                                    </TableRow>
                                </TableHeader>
                                <TableBody>
                                    {fields.into_iter().map(field_row).collect_view()}
                                </TableBody>
                            </Table>
                        }.into_any()
                    }}
                </CardContent>
            </Card>
        </div>
        <Dialog open=open>
            <DialogSurface attr:data-testid="photon-schema-dialog">
                <DialogBody>
                    <DialogTitle>"Schema JSON"</DialogTitle>
                    <DialogContent>
                        <Code text=dialog_json />
                    </DialogContent>
                    <DialogActions>
                        <Button appearance=ButtonAppearance::Secondary on_click=Callback::new(move |_| open.set(false))>
                            "Close"
                        </Button>
                    </DialogActions>
                </DialogBody>
            </DialogSurface>
        </Dialog>
    }
}

/// Loading state for [`TopicSchemaCard`]: the heading and table headers over placeholder rows.
#[component]
pub fn TopicSchemaCardSkeleton() -> impl IntoView {
    view! {
        <Card>
            <SchemaHeader />
            <CardContent>
                <TableSkeleton
                    columns=vec![("Field", "96px"), ("Type", "64px"), ("Required", "56px"), ("Personal", "56px"), ("Note", "160px")]
                    rows=3
                />
            </CardContent>
        </Card>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pretty_schema_indents_or_keeps_what_was_stored() {
        assert_eq!(
            pretty_schema(r#"{"type":"object"}"#),
            "{\n  \"type\": \"object\"\n}"
        );
        assert_eq!(pretty_schema("not json"), "not json");
    }
}
