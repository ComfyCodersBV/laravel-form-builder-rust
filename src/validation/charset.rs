use laravel::validation::regex::Regex;
use laravel::validation::{Field, InputValue, RuleError, ValidationRule};

use crate::php::php_float_string;

const FORMAT_MESSAGE: &str = "The :attribute field format is invalid.";

pub(crate) struct CharsetRule(pub(crate) Regex);

impl ValidationRule for CharsetRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let text = match field.value {
            None | Some(InputValue::Null) => return Ok(()),
            Some(InputValue::String(text)) => text.clone(),
            Some(InputValue::Number(number)) => match number.as_i64() {
                Some(integer) => integer.to_string(),
                None => number
                    .as_f64()
                    .map_or_else(|| number.as_str().to_owned(), php_float_string),
            },
            Some(_) => return Err(field.reject(FORMAT_MESSAGE)),
        };

        if text.is_empty() || self.0.is_match(&text) {
            return Ok(());
        }

        Err(field.reject(FORMAT_MESSAGE))
    }
}
