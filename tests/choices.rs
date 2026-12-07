use laravel::validation::ValidationError;
use serde_json::{Map, Value, json};
use tranquil_tools_form_builder::{
    DependentOption, Error, FieldRule, FormConfig, FormField, FormSettings, Radio, Select, Tags,
    Text,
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

fn grouped_options(form: &FormConfig) -> Value {
    form.props(&FormSettings::default(), "").unwrap()["fields"][0]["options"].clone()
}

#[test]
fn an_individual_radio_keeps_a_false_value() {
    let form = FormConfig::make([
        Radio::make("member").value(true).label("Yes"),
        Radio::make("member").value(false).label("No"),
    ]);

    assert_eq!(
        grouped_options(&form),
        json!([
            { "value": true, "label": "Yes" },
            { "value": false, "label": "No" },
        ])
    );
}

#[test]
fn an_individual_radio_is_disabled_only_by_a_truthy_disabled_value() {
    let form = FormConfig::make([
        Radio::make("plan")
            .value("a")
            .label("A")
            .attributes([("disabled", false)]),
        Radio::make("plan")
            .value("b")
            .label("B")
            .attributes([("disabled", true)]),
    ]);

    assert_eq!(
        grouped_options(&form),
        json!([
            { "value": "a", "label": "A" },
            { "value": "b", "label": "B", "disabled": true },
        ])
    );
}

#[test]
fn an_individual_radio_leaves_out_a_null_value() {
    let form = FormConfig::make([Radio::make("plan").value(Value::Null).label("None")]);

    assert_eq!(grouped_options(&form), json!([{ "label": "None" }]));
}

fn select_schema(select: Select) -> Value {
    FormConfig::make([select])
        .props(&FormSettings::default(), "")
        .unwrap()["fields"][0]
        .clone()
}

#[laravel::test]
async fn dependent_option_rows_may_carry_their_value_under_value() {
    let form = FormConfig::make([Select::make("plan").options_for(
        "member",
        json!({ "yes": [
            { "value": "gold", "label": "Gold" },
            { "value": "silver", "label": "Silver", "disabled": true },
        ] }),
    )]);

    assert_eq!(
        validate(&form, json!({ "member": "yes", "plan": "gold" })).await,
        Ok(json!({ "plan": "gold" }))
    );
    assert!(
        validate(&form, json!({ "member": "yes", "plan": "silver" }))
            .await
            .is_err()
    );
}

#[laravel::test]
async fn a_keyed_dependent_option_row_without_a_value_is_chosen_by_its_key() {
    let options = json!({ "yes": { "7": { "name": "Gold" } } });
    let form = FormConfig::make([Select::make("plan").options_for("member", &options)]);

    assert_eq!(
        validate(&form, json!({ "member": "yes", "plan": "7" })).await,
        Ok(json!({ "plan": "7" }))
    );
    assert_eq!(
        select_schema(Select::make("plan").options_for("member", &options))["dependentOptions"]["options"]
            ["yes"],
        json!([{ "id": "7", "name": "Gold" }])
    );
}

#[test]
fn a_keyed_dependent_option_row_without_a_value_sends_its_key() {
    let schema = select_schema(Select::make("plan").options_for(
        "member",
        json!({ "yes": {
            "7": { "name": "Gold" },
            "8": { "value": "silver", "name": "Silver" },
            "break": { "separator": true },
        } }),
    ));
    let rows = &schema["dependentOptions"]["options"]["yes"];

    assert_eq!(
        serde_json::to_string(rows).unwrap(),
        r#"[{"id":"7","name":"Gold"},{"value":"silver","name":"Silver"},{"separator":true}]"#
    );
}

#[test]
fn keyed_plain_option_rows_stay_the_map_the_frontend_reads() {
    let schema = select_schema(Select::make("plan").options(json!({
        "7": { "name": "Gold" },
        "3": { "name": "Silver" },
    })));

    assert_eq!(
        schema["options"],
        json!({ "7": { "name": "Gold" }, "3": { "name": "Silver" } })
    );
    assert_eq!(schema["optionOrder"], json!(["7", "3"]));
}

#[test]
fn a_keyed_grouped_option_row_without_a_value_sends_its_key() {
    let schema = select_schema(Select::make("plan").option_groups(json!({
        "Metals": { "7": { "name": "Gold" } },
    })));

    assert_eq!(
        serde_json::to_string(&schema["options"]).unwrap(),
        r#"[{"id":"7","name":"Gold","group":"Metals"}]"#
    );
}

#[test]
fn a_select_unique_in_its_repeater_sends_the_flag() {
    let schema = select_schema(
        Select::make("tags")
            .multiple(true)
            .option_groups(json!({ "Fruit": { "1": "Apple" } }))
            .unique_in_repeater(true),
    );

    assert_eq!(schema["uniqueInRepeater"], json!(true));
    assert_eq!(schema["multiple"], json!(true));
    assert_eq!(
        schema["options"],
        json!([{ "id": "1", "name": "Apple", "group": "Fruit" }])
    );
}

#[test]
fn a_select_without_unique_in_repeater_leaves_the_flag_out() {
    let plain = select_schema(Select::make("tags"));
    let removed = select_schema(
        Select::make("tags")
            .unique_in_repeater(true)
            .unique_in_repeater(false),
    );

    assert!(plain.get("uniqueInRepeater").is_none());
    assert!(removed.get("uniqueInRepeater").is_none());
}
