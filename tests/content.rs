use laravel::validation::ValidationError;
use serde_json::{Map, Value, json};
use tranquil_tools_form_builder::{Display, FormConfig, FormField, FormSettings, Text};

fn schema(field: impl Into<FormField>) -> Value {
    Value::Object(field.into().to_schema(&FormSettings::default()))
}

fn input(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(input) => input,
        other => panic!("the input must be an object, not {other}"),
    }
}

async fn validate(form: &FormConfig, value: Value) -> Result<Value, Value> {
    match form
        .validate_input(&input(value), &FormSettings::default())
        .await
    {
        Ok(validated) => Ok(Value::Object(validated)),
        Err(ValidationError::Invalid(errors)) => Err(json!(errors.errors())),
        Err(ValidationError::Failed(error)) => panic!("validation failed: {error}"),
    }
}

#[laravel::test]
async fn a_display_field_is_never_validated_or_returned() {
    let form = FormConfig::make([
        FormField::from(Text::make("prefix")),
        FormField::from(Display::make("preview").rules(["required"])),
    ]);

    assert!(
        form.get_rules(&FormSettings::default())
            .unwrap()
            .iter()
            .all(|(name, _)| name != "preview")
    );
    assert_eq!(
        validate(&form, json!({ "prefix": "AB", "preview": "sent anyway" })).await,
        Ok(json!({ "prefix": "AB" }))
    );
}

#[test]
fn a_display_field_is_not_marked_required_and_sends_its_content_as_text() {
    let display = schema(
        Display::make("preview")
            .required(true)
            .mark_required(true)
            .content(1.5)
            .expression("form.a + form.b"),
    );

    assert_eq!(display["markRequired"], Value::Null);
    assert_eq!(display["rules"], json!([]));
    assert_eq!(display["content"], "1.5");
    assert_eq!(display["expression"], "form.a + form.b");
    assert_eq!(
        schema(Display::make("preview").content("x").content(Value::Null))["content"],
        Value::Null
    );
}

#[test]
fn a_display_field_may_use_a_reserved_name() {
    let form = FormConfig::make([Display::make("data").content("Shown")]);

    assert!(form.props(&FormSettings::default(), "").is_ok());
}
