use laravel::validation::{Field, InputObject, InputValue, RuleError, ValidationRule};

use super::dates::items;
use crate::option::{DependentOption, DisabledOption};
use crate::php::php_float_string;

const PHP_TRIMMED: &[char] = &[' ', '\t', '\n', '\r', '\0', '\x0B'];

pub(crate) const INVALID_MESSAGE: &str = "The selected :attribute is invalid.";

pub(crate) struct Dependent(pub(crate) DependentOption);

pub(crate) struct Disabled(pub(crate) DisabledOption);

pub(crate) struct Choices(pub(crate) Vec<String>);

impl ValidationRule for Dependent {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if is_blank(field.value) {
            return Ok(());
        }

        let controlling_value =
            controlling_value(input_at(field.input, &self.0.controlling_path(field.name)));

        let allowed = items(field.value).into_iter().all(|item| {
            scalar_string(item).is_some_and(|value| self.0.allows(&controlling_value, &value))
        });

        if allowed {
            return Ok(());
        }

        Err(field.reject(INVALID_MESSAGE))
    }
}

impl ValidationRule for Disabled {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if is_blank(field.value) {
            return Ok(());
        }

        let disabled = items(field.value)
            .into_iter()
            .filter_map(scalar_string)
            .any(|value| self.0.disables(&value));

        if disabled {
            return Err(field.reject(INVALID_MESSAGE));
        }

        Ok(())
    }
}

impl ValidationRule for Choices {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let allowed = match field.value {
            Some(InputValue::Array(items)) => items.iter().all(|item| self.allows(item)),
            Some(InputValue::Object(items)) => items.values().all(|item| self.allows(item)),
            Some(value) => self.allows(value),
            None => false,
        };

        if allowed {
            return Ok(());
        }

        Err(field.reject(INVALID_MESSAGE))
    }
}

impl Choices {
    fn allows(&self, value: &InputValue) -> bool {
        let text = match value {
            InputValue::Null => Some(String::new()),
            other => scalar_string(other),
        };

        text.is_some_and(|text| self.0.contains(&text))
    }
}

fn is_blank(value: Option<&InputValue>) -> bool {
    value
        .and_then(InputValue::as_str)
        .is_some_and(|text| text.trim_matches(PHP_TRIMMED).is_empty())
}

pub(crate) fn input_at<'a>(input: &'a InputObject, path: &str) -> Option<&'a InputValue> {
    let mut segments = path.split('.');
    let mut current = input.get(segments.next()?)?;

    for segment in segments {
        current = match current {
            InputValue::Object(object) => object.get(segment)?,
            InputValue::Array(items) => items.get(segment.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }

    Some(current)
}

fn controlling_value(value: Option<&InputValue>) -> String {
    match value {
        Some(InputValue::Bool(true)) => "1".to_owned(),
        Some(InputValue::Bool(false)) => "0".to_owned(),
        Some(value) => scalar_string(value).unwrap_or_default(),
        None => String::new(),
    }
}

fn scalar_string(value: &InputValue) -> Option<String> {
    match value {
        InputValue::Bool(true) => Some("1".to_owned()),
        InputValue::Bool(false) => Some(String::new()),
        InputValue::String(text) => Some(text.clone()),
        InputValue::Number(number) => Some(match number.as_i64() {
            Some(integer) => integer.to_string(),
            None => number
                .as_f64()
                .map_or_else(|| number.as_str().to_owned(), php_float_string),
        }),
        _ => None,
    }
}
