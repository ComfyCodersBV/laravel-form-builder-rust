use laravel::validation::ValidationError;
use serde_json::{Map, Value, json};
use tranquil_tools_form_builder::{
    Checkbox, Error, FormConfig, FormField, FormSettings, Radio, Section, Select, Step, Tags, Text,
};

fn props(form: &FormConfig, query: &str) -> Value {
    form.props(&FormSettings::default(), query).unwrap()
}

fn rules(form: &FormConfig) -> Value {
    let rules: Map<String, Value> = form
        .get_rules(&FormSettings::default())
        .unwrap()
        .into_iter()
        .map(|(name, rules)| (name, json!(rules)))
        .collect();

    Value::Object(rules)
}

async fn validate(form: &FormConfig, input: Value) -> Result<Value, Value> {
    let Value::Object(input) = input else {
        panic!("the input must be an object");
    };

    match form.validate_input(&input, &FormSettings::default()).await {
        Ok(values) => Ok(Value::Object(values)),
        Err(ValidationError::Invalid(errors)) => Err(json!(errors.errors())),
        Err(ValidationError::Failed(error)) => panic!("validation failed: {error}"),
    }
}

fn action_form(fields: Vec<FormField>) -> FormConfig {
    FormConfig::make([Radio::make("action")
        .options(json!({ "rebook": "Rebook", "return": "Return" }))
        .required(true)])
    .fields(fields)
}

#[test]
fn a_section_sends_its_title_escaped_description_columns_and_fields() {
    let form = FormConfig::make([
        Section::make("")
            .title("Contact")
            .description("How we <reach> you")
            .columns(9)
            .field(Text::make("email").required(true)),
        Section::make("html").description_html("<b>Bold</b>"),
    ]);
    let fields = &props(&form, "")["fields"];

    assert_eq!(fields[0]["type"], "section");
    assert_eq!(fields[0]["name"], Value::Null);
    assert_eq!(fields[0]["title"], "Contact");
    assert_eq!(fields[0]["description"], "How we &lt;reach&gt; you");
    assert_eq!(fields[0]["columns"], 6);
    assert_eq!(fields[0]["rules"], json!([]));
    assert!(fields[0].get("markRequired").is_none());
    assert_eq!(fields[0]["fields"][0]["name"], "email");
    assert_eq!(fields[0]["fields"][0]["markRequired"], true);
    assert_eq!(fields[1]["name"], "html");
    assert_eq!(fields[1]["description"], "<b>Bold</b>");
}

#[test]
fn a_step_is_a_section_of_type_step() {
    let form = FormConfig::make([Step::make("contact")
        .title("Contact")
        .fields([Text::make("email")])]);
    let step = &props(&form, "")["fields"][0];

    assert_eq!(step["type"], "step");
    assert_eq!(step["name"], "contact");
    assert_eq!(step["fields"][0]["name"], "email");
}

#[test]
fn radios_inside_a_section_become_one_group() {
    let form = FormConfig::make([Section::make("").fields([
        Radio::make("plan").value("starter"),
        Radio::make("plan").value("pro"),
    ])]);
    let fields = &props(&form, "")["fields"][0]["fields"];

    assert_eq!(fields.as_array().map(Vec::len), Some(1));
    assert_eq!(fields[0]["type"], "radios");
}

#[test]
fn sections_and_steps_contribute_the_rules_of_their_fields_without_a_rule_of_their_own() {
    let form = FormConfig::new()
        .field(Text::make("name").rules(["required"]))
        .field(
            Step::make("who").rules(["required"]).field(
                Section::make("contact")
                    .field(Text::make("email").rules(["required", "email"]))
                    .field(Section::make("").field(Text::make("phone").rules(["nullable"]))),
            ),
        );

    assert_eq!(
        rules(&form),
        json!({
            "name": ["required"],
            "email": ["required", "email"],
            "phone": ["nullable"],
        })
    );
}

#[test]
fn a_hidden_section_excludes_its_fields_before_their_own_conditions() {
    let form = action_form(vec![
        Checkbox::make("express").into(),
        Section::make("")
            .when("action", "rebook")
            .field(
                Section::make("")
                    .when("express", true)
                    .field(Text::make("courier").when("express", true).required(true)),
            )
            .into(),
        Text::make("tracking")
            .when("courier", "other")
            .required(true)
            .into(),
    ]);

    assert_eq!(
        rules(&form)["courier"],
        json!([
            "exclude_unless:action,rebook",
            "exclude_unless:express,true,1",
            "exclude_unless:express,true,1",
            "required",
        ])
    );
    assert_eq!(
        rules(&form)["tracking"],
        json!([
            "exclude_unless:courier,other",
            "exclude_unless:action,rebook",
            "exclude_unless:express,true,1",
            "required",
        ])
    );
    assert_eq!(
        props(&form, "")["fields"][3]["when"],
        json!({
            "field": "courier",
            "values": ["other"],
            "also": [
                { "field": "action", "values": ["rebook"] },
                { "field": "express", "values": ["true", "1"] },
            ],
        })
    );
}

#[laravel::test]
async fn a_field_hidden_by_its_section_is_not_validated_or_returned() {
    let form = action_form(vec![
        Checkbox::make("express").into(),
        Section::make("")
            .when("action", "rebook")
            .field(Text::make("courier").when("express", true).required(true))
            .into(),
    ]);

    assert_eq!(
        validate(&form, json!({ "action": "rebook", "express": "0" })).await,
        Ok(json!({ "action": "rebook", "express": "0" }))
    );
    assert_eq!(
        validate(
            &form,
            json!({ "action": "return", "express": "1", "courier": "x" })
        )
        .await,
        Ok(json!({ "action": "return", "express": "1" }))
    );
    assert_eq!(
        validate(&form, json!({ "action": "rebook", "express": "1" })).await,
        Err(json!({ "courier": ["The courier field is required."] }))
    );
}

#[laravel::test]
async fn fields_inside_sections_are_prepared_named_and_returned() {
    let form = FormConfig::make([Step::make("details").field(
        Section::make("")
            .field(Text::make("arrival_on").label("Arrival").required(true))
            .field(Tags::make("cc").emails(true)),
    )])
    .labels_as_attributes(true);

    assert_eq!(
        validate(&form, json!({ "cc": "jane@example.com, nope" })).await,
        Err(json!({
            "arrival_on": ["The Arrival field is required."],
            "cc.1": ["The cc.1 field must be a valid email address."],
        }))
    );
    assert_eq!(
        validate(
            &form,
            json!({ "arrival_on": "today", "cc": "jane@example.com", "other": 1 })
        )
        .await,
        Ok(json!({ "arrival_on": "today", "cc": ["jane@example.com"] }))
    );
}

#[test]
fn fields_inside_sections_and_steps_are_filled_from_nested_data_and_the_query() {
    let form = FormConfig::new()
        .field(Section::make("").field(Select::make("database_credentials.driver")))
        .field(Step::make("").fields([Text::make("database_credentials.host"), Text::make("q")]))
        .method("GET")
        .fill(json!({
            "database_credentials": { "driver": "mysql", "host": "db.internal" },
        }));

    let defaults = &props(&form, "q=hall&database_credentials=x")["defaults"];

    assert_eq!(defaults["database_credentials.driver"], "mysql");
    assert_eq!(defaults["database_credentials.host"], "db.internal");
    assert_eq!(defaults["q"], "hall");
}

#[test]
fn a_reserved_name_inside_a_step_or_section_is_a_definition_error() {
    let form =
        FormConfig::make([Step::make("details").field(Section::make("").field(Text::make("get")))]);

    match form.props(&FormSettings::default(), "") {
        Err(Error::Definition(problem)) => assert!(problem.contains("\"get\"")),
        Ok(props) => panic!("the form rendered: {props}"),
    }

    assert!(
        FormConfig::make([Step::make("data").fields([Text::make("database")])])
            .props(&FormSettings::default(), "")
            .is_ok()
    );
}

#[test]
fn a_cloned_form_keeps_the_conditions_it_inherits() {
    let form = action_form(vec![
        Section::make("")
            .when("action", "rebook")
            .field(Text::make("courier"))
            .into(),
        Text::make("tracking")
            .when("courier", "other")
            .required(true)
            .into(),
    ]);
    let cloned = form.clone();

    drop(form);

    assert_eq!(
        props(&cloned, "")["fields"][2]["when"]["also"],
        json!([{ "field": "action", "values": ["rebook"] }])
    );
    assert_eq!(
        rules(&cloned)["tracking"],
        json!([
            "exclude_unless:courier,other",
            "exclude_unless:action,rebook",
            "required"
        ])
    );
}
