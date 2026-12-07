use laravel::validation::{Field, InputValue, Message, RuleError, ValidationRule};

use crate::php::{numeric_string, php_float_string};
use crate::upload::{Uploads, is_placeholder};

pub(crate) struct Numeric;

pub(crate) struct Integer;

pub(crate) struct Boolean;

pub(crate) struct List;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SizeType {
    Text,
    Numeric,
    Array,
}

pub(crate) struct Limit {
    pub(crate) value: f64,
    pub(crate) text: String,
}

pub(crate) enum Size {
    Min(SizeType, Limit),
    Max(SizeType, Limit),
    Between(SizeType, Limit, Limit),
    Exact(SizeType, Limit),
}

pub(crate) struct SizeRule {
    pub(crate) size: Size,
    pub(crate) uploads: Uploads,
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
        if field.value.and_then(integer_value).is_some() {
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
        ) && !is_placeholder(field.value)
        {
            return Ok(());
        }

        Err(field.reject("The :attribute field must be an array."))
    }
}

impl ValidationRule for SizeRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let file = self.uploads.file(field.value, field.name);
        let size = match file {
            Some(file) => Some(file.size() as f64 / 1024.0),
            None => field
                .value
                .and_then(|value| size_of(value, self.size.size_type())),
        };

        let Some(size) = size else {
            return Ok(());
        };

        if self.size.passes(size) {
            return Ok(());
        }

        let message = match (file, self.size.size_type()) {
            (Some(_), SizeType::Text) => self.size.file_message(),
            _ => self.size.message(),
        };

        Err(field.reject(message))
    }
}

impl Size {
    fn passes(&self, size: f64) -> bool {
        match self {
            Self::Min(_, min) => size >= min.value,
            Self::Max(_, max) => size <= max.value,
            Self::Between(_, min, max) => size >= min.value && size <= max.value,
            Self::Exact(_, exact) => size == exact.value,
        }
    }

    fn file_message(&self) -> Message {
        match self {
            Self::Min(_, min) => {
                Message::new("The :attribute field must be at least :min kilobytes.")
                    .with("min", min.text.clone())
            }
            Self::Max(_, max) => {
                Message::new("The :attribute field must not be greater than :max kilobytes.")
                    .with("max", max.text.clone())
            }
            Self::Between(_, min, max) => {
                Message::new("The :attribute field must be between :min and :max kilobytes.")
                    .with("min", min.text.clone())
                    .with("max", max.text.clone())
            }
            Self::Exact(_, exact) => Message::new("The :attribute field must be :size kilobytes.")
                .with("size", exact.text.clone()),
        }
    }

    fn size_type(&self) -> SizeType {
        match self {
            Self::Min(size_type, _)
            | Self::Max(size_type, _)
            | Self::Between(size_type, _, _)
            | Self::Exact(size_type, _) => *size_type,
        }
    }

    fn message(&self) -> Message {
        match self {
            Self::Min(size_type, min) => Message::new(match size_type {
                SizeType::Text => "The :attribute field must be at least :min characters.",
                SizeType::Numeric => "The :attribute field must be at least :min.",
                SizeType::Array => "The :attribute field must have at least :min items.",
            })
            .with("min", min.text.clone()),
            Self::Max(size_type, max) => Message::new(match size_type {
                SizeType::Text => "The :attribute field must not be greater than :max characters.",
                SizeType::Numeric => "The :attribute field must not be greater than :max.",
                SizeType::Array => "The :attribute field must not have more than :max items.",
            })
            .with("max", max.text.clone()),
            Self::Between(size_type, min, max) => Message::new(match size_type {
                SizeType::Text => "The :attribute field must be between :min and :max characters.",
                SizeType::Numeric => "The :attribute field must be between :min and :max.",
                SizeType::Array => "The :attribute field must have between :min and :max items.",
            })
            .with("min", min.text.clone())
            .with("max", max.text.clone()),
            Self::Exact(size_type, exact) => Message::new(match size_type {
                SizeType::Text => "The :attribute field must be :size characters.",
                SizeType::Numeric => "The :attribute field must be :size.",
                SizeType::Array => "The :attribute field must contain :size items.",
            })
            .with("size", exact.text.clone()),
        }
    }
}

fn size_of(value: &InputValue, size_type: SizeType) -> Option<f64> {
    let numeric = size_type == SizeType::Numeric;

    match value {
        InputValue::Number(number) if numeric => number.as_f64(),
        InputValue::String(text) if numeric && numeric_string(text).is_some() => {
            numeric_string(text)
        }
        InputValue::Null | InputValue::Bool(false) => Some(0.0),
        InputValue::Bool(true) => Some(1.0),
        InputValue::String(text) => Some(text.chars().count() as f64),
        InputValue::Number(number) => Some(
            number_text(number.as_i64(), number.as_f64())
                .chars()
                .count() as f64,
        ),
        InputValue::Array(items) => Some(items.len() as f64),
        InputValue::Object(object) => Some(object.len() as f64),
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

pub(crate) fn integer_value(value: &InputValue) -> Option<i64> {
    match value {
        InputValue::Number(number) => number.as_i64().or_else(|| {
            number
                .as_f64()
                .filter(|float| {
                    float.fract() == 0.0 && *float >= i64::MIN as f64 && *float < i64::MAX as f64
                })
                .map(|float| float as i64)
        }),
        InputValue::String(text) => integer_text(text),
        InputValue::Bool(true) => Some(1),
        _ => None,
    }
}

fn integer_text(text: &str) -> Option<i64> {
    let trimmed = text.trim_matches(|character: char| " \t\n\r\x0B".contains(character));
    let digits = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);

    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    if digits.len() > 1 && digits.starts_with('0') {
        return None;
    }

    trimmed.parse::<i64>().ok()
}

#[cfg(test)]
mod tests {
    use super::integer_text;

    #[test]
    fn it_reads_integers_like_filter_validate_int() {
        for integer in ["0", "-0", "42", " 42 ", "+7", "-9223372036854775808"] {
            assert!(integer_text(integer).is_some(), "{integer} is an integer");
        }

        for text in ["", "01", "1.0", "1e3", "abc", "9223372036854775808", "- 1"] {
            assert!(integer_text(text).is_none(), "{text} is not an integer");
        }
    }
}
