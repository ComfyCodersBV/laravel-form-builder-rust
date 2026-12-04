use std::time::{Duration, Instant};

use laravel::validation::ValidationError;
use serde_json::{Map, Value, json};
use tranquil_tools_form_builder::{FormConfig, FormSettings, Number, Repeater, Select, Text};

fn barrels() -> FormConfig {
    FormConfig::make([Repeater::make("barrels")
        .field(
            Select::make("kind")
                .options(json!({ "full": "Full", "empty": "Empty" }))
                .required(true),
        )
        .field(
            Number::make("weight")
                .when("kind", "full")
                .required(true)
                .min_value(1),
        )
        .field(Text::make("seal").rules(["nullable", "string"]))])
}

fn rows(count: usize) -> Map<String, Value> {
    let rows: Vec<Value> = (0..count)
        .map(|index| match index % 2 {
            0 => json!({ "kind": "full", "weight": "12", "seal": "S" }),
            _ => json!({ "kind": "empty", "weight": "" }),
        })
        .collect();
    let mut input = Map::new();

    input.insert("barrels".to_owned(), Value::Array(rows));

    input
}

#[laravel::test]
async fn thousands_of_repeater_rows_are_validated_in_linear_time() {
    let started = Instant::now();
    let validated = barrels()
        .validate_input(&rows(4000), &FormSettings::default())
        .await
        .unwrap_or_else(|_| panic!("the rows are valid"));

    assert!(started.elapsed() < Duration::from_secs(10));

    let Some(Value::Array(validated_rows)) = validated.get("barrels") else {
        panic!("the rows come back as a list");
    };

    assert_eq!(validated_rows.len(), 4000);
    assert_eq!(
        validated_rows[0],
        json!({ "kind": "full", "weight": "12", "seal": "S" })
    );
    assert_eq!(validated_rows[1], json!({ "kind": "empty" }));
}

#[laravel::test]
async fn more_rows_than_the_validator_expands_fail_with_a_validation_error() {
    let started = Instant::now();
    let result = barrels()
        .validate_input(&rows(7000), &FormSettings::default())
        .await;

    assert!(started.elapsed() < Duration::from_secs(10));

    let Err(ValidationError::Invalid(errors)) = result else {
        panic!("too many rows are invalid input");
    };

    assert_eq!(
        json!(errors.errors()),
        json!({ "barrels": ["The barrels field has more than 20000 values to validate."] })
    );
}

#[laravel::test]
async fn the_errors_of_a_repeater_follow_laravels_rule_order() {
    let form = FormConfig::make([
        tranquil_tools_form_builder::FormField::from(Text::make("title").required(true)),
        tranquil_tools_form_builder::FormField::from(
            Repeater::make("lines")
                .field(Text::make("name").required(true))
                .field(Number::make("quantity").rules(["integer"])),
        ),
        tranquil_tools_form_builder::FormField::from(Text::make("note").required(true)),
    ]);
    let Value::Object(input) = json!({
        "lines": [
            { "name": "", "quantity": "x" },
            { "name": "", "quantity": "y" },
        ],
    }) else {
        unreachable!();
    };

    let Err(ValidationError::Invalid(errors)) =
        form.validate_input(&input, &FormSettings::default()).await
    else {
        panic!("the lines are invalid");
    };
    let fields: Vec<&str> = errors.errors().keys().map(String::as_str).collect();

    assert_eq!(
        fields,
        [
            "title",
            "note",
            "lines.0.name",
            "lines.1.name",
            "lines.0.quantity",
            "lines.1.quantity",
        ]
    );
}
