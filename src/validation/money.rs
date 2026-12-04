use laravel::validation::{Field, Message, RuleError, ValidationRule};

use super::types::integer_value;
use crate::money::MoneyBounds;
use crate::translations::validation_translation;

pub(crate) struct MoneyRange {
    pub(crate) rule: MoneyBounds,
    pub(crate) locale: String,
}

impl ValidationRule for MoneyRange {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(amount) = field.value.and_then(integer_value) else {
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
