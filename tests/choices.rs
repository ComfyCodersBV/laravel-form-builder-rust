use laravel::validation::ValidationError;
use serde_json::{Map, Value, json};
use tranquil_tools_form_builder::{DependentOption, FieldRule, FormConfig, FormSettings, Text};

async fn validate(form: &FormConfig, value: Value) -> Result<Value, Value> {
    let Value::Object(input) = value else {
        panic!("the input must be an object");
    };

    match form.validate_input(&input, &FormSettings::default()).await {
        Ok(validated) => Ok(Value::Object(validated)),
        Err(ValidationError::Invalid(errors)) => Err(json!(errors.errors())),
        Err(ValidationError::Failed(error)) => panic!("validation failed: {error}"),
    }
}

#[laravel::test]
async fn a_dependent_option_reads_the_field_it_depends_on_next_to_its_own_name() {
    let rule = DependentOption::new("post_id", "kind", [("income", ["9"])]);
    let form = FormConfig::make([Text::make("line.post_id").rules([FieldRule::from(rule)])]);
    let line = |kind: &str| {
        let mut line = Map::new();
        line.insert("kind".to_owned(), json!(kind));
        line.insert("post_id".to_owned(), json!("9"));
        json!({ "line": line, "kind": "expense" })
    };

    assert!(validate(&form, line("income")).await.is_ok());
    assert_eq!(
        validate(&form, line("expense")).await,
        Err(json!({ "line.post_id": ["The selected line.post id is invalid."] }))
    );
}
