use serde_json::{Value, json};
use tranquil_tools_form_builder::{FormField, FormSettings, Text};

fn schema(field: impl Into<FormField>) -> Value {
    Value::Object(field.into().to_schema(&FormSettings::default()))
}

#[test]
fn a_required_rule_marks_the_label_unless_the_field_says_otherwise() {
    assert_eq!(
        schema(Text::make("title").required(true))["markRequired"],
        true
    );
    assert_eq!(
        schema(Text::make("title").required(true).mark_required(false))["markRequired"],
        Value::Null
    );
    assert_eq!(
        schema(Text::make("title").mark_required(true))["markRequired"],
        true
    );
}

#[test]
fn later_rules_come_before_earlier_ones_without_duplicates() {
    let field = Text::make("title")
        .rules(["string", "max:255"])
        .rules(["nullable", "string"]);

    assert_eq!(
        schema(field)["rules"],
        json!(["nullable", "string", "max:255"])
    );
}

#[test]
fn help_escapes_its_text_unless_it_is_html() {
    assert_eq!(
        schema(Text::make("title").help("<b>Tip</b>"))["help"],
        "&lt;b&gt;Tip&lt;/b&gt;"
    );
    assert_eq!(
        schema(Text::make("title").help_html("<b>Tip</b>"))["help"],
        "<b>Tip</b>"
    );

    let plain = schema(Text::make("title").help_text("a < b").help("Other"));

    assert_eq!(plain["help"], "Other");
    assert_eq!(plain["helpText"], Value::Null);
}
