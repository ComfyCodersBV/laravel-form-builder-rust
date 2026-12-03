mod common;

use laravel::testing::prelude::*;
use serde_json::{Map, Value};

const PHP_PROPS: &str = include_str!("fixtures/php-props.json");
const PHP_VALIDATION: &str = include_str!("fixtures/php-validation.json");
const SCENARIOS: &str = include_str!("fixtures/scenarios.json");
const VALIDATION_SCENARIOS: &str = include_str!("fixtures/validation-scenarios.json");
const PHP_PROPS_FILE_VARIABLE: &str = "PHP_PROPS_FILE";
const PHP_VALIDATION_FILE_VARIABLE: &str = "PHP_VALIDATION_FILE";

fn scenarios(themed: bool) -> Vec<(String, String)> {
    let scenarios: Map<String, Value> = serde_json::from_str(SCENARIOS).unwrap();

    assert!(!scenarios.is_empty(), "the scenario fixture is empty");

    scenarios
        .into_iter()
        .filter(|(scenario, _)| common::is_themed(scenario) == themed)
        .map(|(scenario, query)| (scenario, query.as_str().unwrap().to_owned()))
        .collect()
}

fn validation_scenarios(themed: bool) -> Vec<(String, Vec<Value>)> {
    let scenarios: Map<String, Value> = serde_json::from_str(VALIDATION_SCENARIOS).unwrap();

    assert!(
        !scenarios.is_empty(),
        "the validation scenario fixture is empty"
    );

    scenarios
        .into_iter()
        .filter(|(scenario, _)| common::is_themed(scenario) == themed)
        .map(|(scenario, inputs)| (scenario, inputs.as_array().unwrap().clone()))
        .collect()
}

fn php_fixtures() -> Vec<(String, Value)> {
    fixtures(
        "tests/fixtures/php-props.json",
        PHP_PROPS,
        PHP_PROPS_FILE_VARIABLE,
    )
}

fn php_validation_fixtures() -> Vec<(String, Value)> {
    fixtures(
        "tests/fixtures/php-validation.json",
        PHP_VALIDATION,
        PHP_VALIDATION_FILE_VARIABLE,
    )
}

fn fixtures(committed: &str, contents: &str, variable: &str) -> Vec<(String, Value)> {
    let mut fixtures = vec![(
        committed.to_owned(),
        serde_json::from_str(contents).unwrap(),
    )];

    if let Some(path) = std::env::var_os(variable).filter(|path| !path.is_empty()) {
        let contents = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{variable} {} unreadable: {error}", path.display()));

        fixtures.push((
            path.to_string_lossy().into_owned(),
            serde_json::from_str(&contents).unwrap(),
        ));
    }

    fixtures
}

fn differences(path: &str, expected: &Value, actual: &Value, found: &mut Vec<String>) {
    match (expected, actual) {
        (Value::Object(expected), Value::Object(actual)) => {
            for key in expected
                .keys()
                .chain(actual.keys().filter(|key| !expected.contains_key(*key)))
            {
                differences(
                    &format!("{path}.{key}"),
                    expected.get(key).unwrap_or(&Value::Null),
                    actual.get(key).unwrap_or(&Value::Null),
                    found,
                );
            }

            let expected_keys: Vec<&String> = expected.keys().collect();
            let actual_keys: Vec<&String> = actual.keys().collect();

            if expected_keys != actual_keys {
                found.push(format!(
                    "{path}: key order {expected_keys:?} != {actual_keys:?}"
                ));
            }
        }
        (Value::Array(expected), Value::Array(actual)) if expected.len() == actual.len() => {
            for (index, (expected, actual)) in expected.iter().zip(actual).enumerate() {
                differences(&format!("{path}[{index}]"), expected, actual, found);
            }
        }
        (expected, actual) if expected != actual => {
            found.push(format!("{path}: php {expected} != rust {actual}"));
        }
        _ => {}
    }
}

async fn compare(app: &Application, themed: bool) {
    let mut report = Vec::new();

    for (fixture, props) in php_fixtures() {
        for (scenario, query) in scenarios(themed) {
            let response = app.get(format!("/forms/{scenario}?{query}")).await;

            response.assert_ok();

            differences(
                &format!("{fixture}: {scenario}"),
                &props[&scenario],
                &response.json(),
                &mut report,
            );
        }
    }

    assert!(report.is_empty(), "props differ:\n{}", report.join("\n"));
}

async fn compare_validation(app: &Application, themed: bool) {
    let mut report = Vec::new();

    for (fixture, expected) in php_validation_fixtures() {
        for (scenario, inputs) in validation_scenarios(themed) {
            let rules = app.get(format!("/rules/{scenario}")).await;

            rules.assert_ok();

            let mut actual = rules.json();
            let mut results = Vec::new();

            for input in inputs {
                let response = app.post(format!("/validate/{scenario}")).json(input).await;

                response.assert_ok();
                results.push(response.json());
            }

            actual["results"] = Value::Array(results);

            differences(
                &format!("{fixture}: {scenario}"),
                &expected[&scenario],
                &actual,
                &mut report,
            );
        }
    }

    assert!(
        report.is_empty(),
        "validation differs:\n{}",
        report.join("\n")
    );
}

#[laravel::test(app = common::app)]
async fn every_validation_scenario_matches_php(app: Application) {
    compare_validation(&app, false).await;
}

#[laravel::test(app = common::themed_app)]
async fn every_themed_validation_scenario_matches_php(app: Application) {
    compare_validation(&app, true).await;
}

#[laravel::test(app = common::app)]
async fn every_scenario_matches_the_php_props(app: Application) {
    compare(&app, false).await;
}

#[laravel::test(app = common::themed_app)]
async fn every_themed_scenario_matches_the_php_props(app: Application) {
    compare(&app, true).await;
}
