use laravel::validation::ValidationError;
use serde_json::{Map, Value, json};
use tranquil_tools_form_builder::{
    DependentOption, Error, FieldRule, FormConfig, FormField, FormSettings, Select, Tags, Text,
};

fn problem(form: FormConfig) -> String {
    match form.props(&FormSettings::default(), "") {
        Err(Error::Definition(problem)) => problem,
        Ok(props) => panic!("the form rendered: {props}"),
    }
}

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

#[test]
fn a_select_that_searches_on_the_server_cannot_select_several_options_or_depend_on_a_field() {
    let multiple = FormConfig::make([Select::make("owners").multiple(true).search_url("/owners")]);
    let dependent = FormConfig::make([Select::make("post_id")
        .options_for("direction", json!({ "income": { "9": "Bar" } }))
        .search_url("/posts")]);

    assert_eq!(
        problem(multiple),
        "the select \"owners\" cannot search on the server and select multiple options"
    );
    assert_eq!(
        problem(dependent),
        "the select \"post_id\" cannot search on the server and depend on \"direction\""
    );
}

#[test]
fn options_must_serialize_to_a_list_or_a_map() {
    let form = FormConfig::make([Select::make("country").options("nl")]);

    assert!(problem(form).contains("the options of field \"country\""));
}

#[laravel::test]
async fn a_blank_choice_is_left_to_the_presence_rules() {
    let form = FormConfig::make([Select::make("category")
        .options(json!([{ "id": 2, "name": "Energy", "disabled": true }]))
        .options_for("direction", json!({ "expense": { "2": "Energy" } }))]);

    assert_eq!(
        validate(&form, json!({ "category": "  " })).await,
        Ok(json!({ "category": "  " }))
    );
    assert_eq!(
        validate(&form, json!({ "category": null })).await,
        Err(json!({ "category": ["The selected category is invalid."] }))
    );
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

#[laravel::test]
async fn a_dependent_option_compares_a_boolean_or_number_as_php_text() {
    let rule = DependentOption::new("post_id", "kind", [("1", ["9"])]);
    let form = FormConfig::make([Text::make("post_id").rules([FieldRule::from(rule)])]);

    assert!(
        validate(&form, json!({ "kind": true, "post_id": "9" }))
            .await
            .is_ok()
    );
    assert!(
        validate(&form, json!({ "kind": 1.0, "post_id": "9" }))
            .await
            .is_ok()
    );
    assert_eq!(
        validate(&form, json!({ "kind": 2, "post_id": "9" })).await,
        Err(json!({ "post_id": ["The selected post id is invalid."] }))
    );
}

#[laravel::test]
async fn the_entry_errors_of_every_tags_field_come_after_the_other_errors() {
    let form = FormConfig::make([
        FormField::from(Tags::make("to").emails(true)),
        FormField::from(Tags::make("cc").emails(true)),
        FormField::from(Text::make("subject").required(true)),
    ]);
    let errors = validate(
        &form,
        json!({ "to": ["jane@example.com", "nope"], "cc": ["bad"] }),
    )
    .await
    .expect_err("the form must fail");
    let keys: Vec<&String> = errors
        .as_object()
        .map_or_else(Vec::new, |errors| errors.keys().collect());

    assert_eq!(keys, ["subject", "to.1", "cc.0"]);
}

#[laravel::test]
async fn a_tags_field_splits_a_pasted_text_and_checks_every_entry() {
    let form = FormConfig::make([Tags::make("to").emails(true).required(true)]);

    assert_eq!(
        validate(
            &form,
            json!({ "to": "jane@example.com; john@example.com,\njane@example.com" })
        )
        .await,
        Ok(json!({ "to": ["jane@example.com", "john@example.com"] }))
    );
    assert_eq!(
        validate(&form, json!({ "to": ["jane@example.com", "nope"] })).await,
        Err(json!({ "to.1": ["The to.1 field must be a valid email address."] }))
    );
}

#[laravel::test]
async fn a_hidden_tags_field_with_a_label_is_left_out() {
    let form = FormConfig::new().field(Text::make("action")).field(
        Tags::make("cc")
            .label("CC")
            .emails(true)
            .when("action", "rebook"),
    );

    assert_eq!(
        validate(&form, json!({ "action": "return", "cc": "nope" })).await,
        Ok(json!({ "action": "return" }))
    );
    assert_eq!(
        validate(&form, json!({ "action": "rebook", "cc": "nope" })).await,
        Err(json!({ "cc.0": ["The CC field must be a valid email address."] }))
    );
}
