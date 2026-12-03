use laravel::validation::{Field, InputValue, Message, RuleError, ValidationRule};

use crate::money::MoneyBounds;
use crate::translations::validation_translation;

pub(crate) struct MoneyRange {
    pub(crate) rule: MoneyBounds,
    pub(crate) locale: String,
}

impl ValidationRule for MoneyRange {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(amount) = field.value.and_then(minor_units) else {
            return Ok(());
        };

        let Some((key, bound)) = self.rule.crossed(amount) else {
            return Ok(());
        };

        Err(field.reject(
            Message::new(validation_translation(&self.locale, key))
                .with("amount", self.rule.format(bound, &self.locale)),
        ))
    }
}

fn minor_units(value: &InputValue) -> Option<i64> {
    match value {
        InputValue::Number(number) => number.as_i64(),
        InputValue::String(text) => {
            let digits = text.strip_suffix('\n').unwrap_or(text);
            let unsigned = digits.strip_prefix('-').unwrap_or(digits);

            if unsigned.is_empty() || !unsigned.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }

            Some(digits.parse::<i64>().unwrap_or(if digits.starts_with('-') {
                i64::MIN
            } else {
                i64::MAX
            }))
        }
        _ => None,
    }
}
