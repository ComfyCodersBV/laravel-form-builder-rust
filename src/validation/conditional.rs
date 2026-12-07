use laravel::validation::Rule;
use serde_json::Value;

use crate::php::{loosely_equal, php_string};

#[derive(Clone, Copy)]
pub(crate) enum Condition {
    If,
    Unless,
}

pub(crate) struct Dependency<'a> {
    pub(crate) actual: Option<&'a Value>,
    pub(crate) other_label: String,
    pub(crate) other_is_boolean: bool,
}

impl Condition {
    pub(crate) fn of(rule: &str) -> Option<Self> {
        match rule {
            "required_if" => Some(Self::If),
            "required_unless" => Some(Self::Unless),
            _ => None,
        }
    }

    pub(crate) fn other_field(parameters: &[String]) -> Result<&str, String> {
        match parameters {
            [other, _, ..] if !other.is_empty() => Ok(other),
            _ => Err("needs the name of another field and at least one value".to_owned()),
        }
    }

    pub(crate) fn required_rule(
        self,
        parameters: &[String],
        dependency: &Dependency<'_>,
    ) -> Option<Rule> {
        let values = &parameters[1..];

        if matches!(self, Self::If) && dependency.actual.is_none() {
            return None;
        }

        let actual = dependency.actual.unwrap_or(&Value::Null);
        let matched = values
            .iter()
            .map(|value| candidate(value, actual, dependency.other_is_boolean))
            .any(|candidate| matches_dependency(actual, &candidate));

        let message = match self {
            Self::If if matched => format!(
                "The :attribute field is required when {} is {}.",
                dependency.other_label,
                displayable(actual)
            ),
            Self::Unless if !matched => format!(
                "The :attribute field is required unless {} is in {}.",
                dependency.other_label,
                values.join(", ")
            ),
            _ => return None,
        };

        Some(Rule::required().message(message))
    }
}

fn candidate(value: &str, actual: &Value, other_is_boolean: bool) -> Value {
    if other_is_boolean || actual.is_boolean() {
        match value {
            "true" => return Value::Bool(true),
            "false" => return Value::Bool(false),
            _ => {}
        }
    }

    if actual.is_null() && value.eq_ignore_ascii_case("null") {
        return Value::Null;
    }

    Value::String(value.to_owned())
}

fn matches_dependency(actual: &Value, candidate: &Value) -> bool {
    if actual.is_boolean() || actual.is_null() {
        return actual == candidate;
    }

    loosely_equal(actual, candidate)
}

fn displayable(value: &Value) -> String {
    match value {
        Value::Array(_) | Value::Object(_) => "array".to_owned(),
        Value::Bool(true) => "true".to_owned(),
        Value::Bool(false) => "false".to_owned(),
        Value::Null => "empty".to_owned(),
        other => php_string(other),
    }
}
