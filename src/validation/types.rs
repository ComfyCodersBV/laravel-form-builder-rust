use laravel::validation::{Field, InputValue, Message, RuleError, ValidationRule};

use crate::php::{numeric_string, php_float_string};

pub(crate) struct Numeric;

pub(crate) struct Integer;

pub(crate) struct Boolean;

pub(crate) struct List;

pub(crate) enum TextSize {
    Min(usize),
    Max(usize),
}

impl ValidationRule for Numeric {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let numeric = match field.value {
            Some(InputValue::Number(_)) => true,
            Some(InputValue::String(text)) => numeric_string(text).is_some(),
            _ => false,
        };

        if numeric {
            return Ok(());
        }

        Err(field.reject("The :attribute field must be a number."))
    }
}

impl ValidationRule for Integer {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let integer = match field.value {
            Some(InputValue::Number(number)) => {
                number.as_i64().is_some()
                    || number.as_f64().is_some_and(|float| float.fract() == 0.0)
            }
            Some(InputValue::String(text)) => is_integer_text(text),
            Some(InputValue::Bool(boolean)) => *boolean,
            _ => false,
        };

        if integer {
            return Ok(());
        }

        Err(field.reject("The :attribute field must be an integer."))
    }
}

impl ValidationRule for Boolean {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let boolean = match field.value {
            Some(InputValue::Bool(_)) => true,
            Some(InputValue::Number(number)) => matches!(number.as_str(), "0" | "1"),
            Some(InputValue::String(text)) => matches!(text.as_str(), "0" | "1"),
            _ => false,
        };

        if boolean {
            return Ok(());
        }

        Err(field.reject("The :attribute field must be true or false."))
    }
}

impl ValidationRule for List {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if matches!(
            field.value,
            Some(InputValue::Array(_) | InputValue::Object(_))
        ) {
            return Ok(());
        }

        Err(field.reject("The :attribute field must be an array."))
    }
}

impl ValidationRule for TextSize {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(size) = field.value.and_then(size_of) else {
            return Ok(());
        };

        match *self {
            Self::Min(min) if size < min => Err(field.reject(
                Message::new("The :attribute field must be at least :min characters.")
                    .with("min", min.to_string()),
            )),
            Self::Max(max) if size > max => Err(field.reject(
                Message::new("The :attribute field must not be greater than :max characters.")
                    .with("max", max.to_string()),
            )),
            _ => Ok(()),
        }
    }
}

fn size_of(value: &InputValue) -> Option<usize> {
    match value {
        InputValue::Null | InputValue::Bool(false) => Some(0),
        InputValue::Bool(true) => Some(1),
        InputValue::String(text) => Some(text.chars().count()),
        InputValue::Number(number) => Some(
            number_text(number.as_i64(), number.as_f64())
                .chars()
                .count(),
        ),
        InputValue::Array(items) => Some(items.len()),
        InputValue::Object(object) => Some(object.len()),
        InputValue::File(_) => None,
    }
}

fn number_text(integer: Option<i64>, float: Option<f64>) -> String {
    match (integer, float) {
        (Some(integer), _) => integer.to_string(),
        (None, Some(float)) => php_float_string(float),
        (None, None) => String::new(),
    }
}

fn is_integer_text(text: &str) -> bool {
    let trimmed = text.trim_matches(|character: char| " \t\n\r\x0B".contains(character));
    let digits = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);

    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }

    if digits.len() > 1 && digits.starts_with('0') {
        return false;
    }

    trimmed.parse::<i64>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::is_integer_text;

    #[test]
    fn it_reads_integers_like_filter_validate_int() {
        for integer in ["0", "-0", "42", " 42 ", "+7", "-9223372036854775808"] {
            assert!(is_integer_text(integer), "{integer} is an integer");
        }

        for text in ["", "01", "1.0", "1e3", "abc", "9223372036854775808", "- 1"] {
            assert!(!is_integer_text(text), "{text} is not an integer");
        }
    }
}
