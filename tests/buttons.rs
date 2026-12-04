use serde_json::{Map, Value, json};
use tranquil_tools_form_builder::{
    Button, DeleteButton, Error, FormBuilderServiceProvider, FormConfig, FormField, FormSettings,
    Submit, Text,
};

fn schema(field: impl Into<FormField>) -> Value {
    schema_with(field, &FormSettings::default())
}

fn schema_with(field: impl Into<FormField>, settings: &FormSettings) -> Value {
    Value::Object(field.into().to_schema(settings))
}

fn definition_error(form: &FormConfig) -> String {
    match form.props(&FormSettings::default(), "") {
        Err(Error::Definition(problem)) => problem,
        other => panic!("expected a definition error, got {other:?}"),
    }
}

#[test]
fn a_submit_and_a_delete_button_fill_in_their_translated_defaults() {
    let dutch = FormBuilderServiceProvider::new().locale("nl");

    assert_eq!(schema(Submit::make())["label"], "Save");
    assert_eq!(schema(Submit::make().label("Publish"))["label"], "Publish");
    assert_eq!(
        schema_with(Submit::make(), dutch.settings())["label"],
        "Opslaan"
    );

    let delete = schema(DeleteButton::make());

    assert_eq!(delete["type"], "delete");
    assert_eq!(delete["label"], "Delete");
    assert_eq!(delete["cancelLabel"], "Cancel");
    assert_eq!(delete["confirmTitle"], "Are you sure?");
    assert_eq!(
        delete["confirmMessage"],
        "This action cannot be undone. This will permanently delete this record."
    );
}

#[test]
fn a_confirmation_gives_a_button_a_cancel_label_unless_it_has_one() {
    let plain = schema(Button::make().label("Go"));

    assert_eq!(plain.get("confirmTitle"), None);
    assert_eq!(plain.get("cancelLabel"), None);
    assert_eq!(
        schema(Button::make().confirm_message("No undo"))["cancelLabel"],
        "Cancel"
    );
    assert_eq!(
        schema(Button::make().confirm_title("Sure?").cancel_label("Nope"))["cancelLabel"],
        "Nope"
    );
}

#[test]
fn an_html_label_keeps_its_markup_and_names_the_button_by_its_text() {
    let labelled = schema(Submit::make().label_html(r#"<svg class="icon"></svg> <b>Save</b>"#));

    assert_eq!(
        labelled["labelHtml"],
        r#"<svg class="icon"></svg> <b>Save</b>"#
    );
    assert_eq!(labelled["label"], "Save");

    let icon_only = schema(Submit::make().label_html("<svg></svg>").aria_label("Add"));

    assert_eq!(icon_only["label"], "Save");
    assert_eq!(icon_only["ariaLabel"], "Add");

    let replaced = schema(Button::make().label_html("<i></i>").label("Text again"));

    assert_eq!(replaced.get("labelHtml"), None);
    assert_eq!(replaced["label"], "Text again");
}

#[test]
fn empty_and_zero_button_options_are_left_out_as_php_filters_them() {
    let button = schema(
        Button::make()
            .variant("0")
            .cancel_label("")
            .confirm_title("Sure?"),
    );

    assert_eq!(button.get("variant"), None);
    assert_eq!(button.get("cancelLabel"), None);
    assert_eq!(button["confirmTitle"], "Sure?");
}

#[test]
fn a_submit_button_takes_the_provider_icon_unless_it_sets_its_own() {
    let provider = FormBuilderServiceProvider::new().submit_icon("save");
    let settings = provider.settings();

    assert_eq!(schema_with(Submit::make(), settings)["icon"], "save");
    assert_eq!(
        schema_with(Submit::make().icon("send"), settings)["icon"],
        "send"
    );
    assert_eq!(
        schema_with(Submit::make().icon(""), settings).get("icon"),
        None
    );
    assert_eq!(
        schema_with(Button::named("other"), settings).get("icon"),
        None
    );
    assert_eq!(
        schema(DeleteButton::make().icon("trash-2"))["icon"],
        "trash-2"
    );
}

#[test]
fn a_button_without_a_name_sends_null_and_has_no_rules() {
    let form = FormConfig::make([
        FormField::from(Text::make("title")),
        FormField::from(Submit::make()),
        FormField::from(Button::named("archive").label("Archive")),
    ]);
    let props = form.props(&FormSettings::default(), "").unwrap();
    let rules: Map<String, Value> = form
        .get_rules(&FormSettings::default())
        .unwrap()
        .into_iter()
        .map(|(name, rules)| (name, json!(rules)))
        .collect();

    assert_eq!(props["fields"][1]["name"], Value::Null);
    assert_eq!(Value::Object(rules), json!({ "title": [], "archive": [] }));
}

#[test]
fn a_button_refuses_an_event_without_a_name_or_next_to_a_delete_url() {
    let unnamed = FormConfig::make([Button::named("go").emit(" ")]);
    let both = FormConfig::make([Button::named("remove")
        .delete_url("/items/1")
        .emit("removed")]);

    assert!(definition_error(&unnamed).contains("emits an event without a name"));
    assert!(definition_error(&both).contains("has a delete URL and emits \"removed\""));
}

#[test]
fn an_unsafe_delete_url_is_left_out_but_still_counts_against_an_event() {
    assert_eq!(
        schema(DeleteButton::make().delete_url("/items/1"))["deleteUrl"],
        "/items/1"
    );

    for url in [
        "javascript:alert(1)",
        "java\tscript:alert(1)",
        "data:text/html,x",
    ] {
        assert_eq!(
            schema(DeleteButton::make().delete_url(url)).get("deleteUrl"),
            None
        );
        assert_eq!(
            schema(Submit::make().delete_url(url)).get("deleteUrl"),
            None
        );
    }

    let both = FormConfig::make([Button::named("remove")
        .delete_url("javascript:alert(1)")
        .emit("removed")]);

    assert!(definition_error(&both).contains("has a delete URL and emits \"removed\""));
}
