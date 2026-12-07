use std::cmp::Ordering;

use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;
use laravel::validation::{Field, InputValue, Message, RuleError, ValidationRule};

use super::options::input_at;
use crate::date::{AvailableDate, Crossed, DateBounds, Linked, linked_date};
use crate::moment::{Parsed, is_calendar_moment, local_timestamp, parse, readable_moment};
use crate::php::loosely_equal_strings;

const UNREADABLE_DATE_MESSAGE: &str = "The :attribute field must be a valid date.";

pub(crate) struct Availability {
    pub(crate) rule: AvailableDate,
    pub(crate) message: String,
}

pub(crate) struct Bounds {
    pub(crate) rule: DateBounds,
    pub(crate) timezone: TimeZone,
    pub(crate) min_message: String,
    pub(crate) max_message: String,
}

pub(crate) struct CalendarDate;

pub(crate) struct DateFormat {
    pub(crate) formats: Vec<String>,
}

#[derive(Clone, Copy)]
pub(crate) enum Comparison {
    After,
    AfterOrEqual,
    Before,
    BeforeOrEqual,
    Equals,
}

pub(crate) struct DateComparison {
    pub(crate) comparison: Comparison,
    pub(crate) other: String,
    pub(crate) format: Option<String>,
    pub(crate) other_format: Option<String>,
    pub(crate) timezone: TimeZone,
}

impl ValidationRule for Availability {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let rejected = items(field.value)
            .into_iter()
            .filter_map(InputValue::as_str)
            .any(|item| self.rule.rejects(item));

        if rejected {
            return Err(field.reject(self.message.as_str()));
        }

        Ok(())
    }
}

impl ValidationRule for Bounds {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let linked_value = |from: Option<&str>| {
            from.and_then(|from| input_at(field.input, &self.rule.linked_path(field.name, from)))
                .and_then(InputValue::as_str)
                .and_then(linked_date)
        };
        let linked = Linked {
            min: linked_value(self.rule.min_from()),
            max: linked_value(self.rule.max_from()),
        };

        for item in items(field.value) {
            if is_blank(item) {
                continue;
            }

            let Some(text) = item.as_str().filter(|text| readable_moment(text).is_some()) else {
                return Err(field.reject(UNREADABLE_DATE_MESSAGE));
            };

            match self.rule.crossed(text, &self.timezone, linked) {
                Some(Crossed::Min(date)) => {
                    return Err(
                        field.reject(Message::new(self.min_message.as_str()).with("date", date))
                    );
                }
                Some(Crossed::Max(date)) => {
                    return Err(
                        field.reject(Message::new(self.max_message.as_str()).with("date", date))
                    );
                }
                None => {}
            }
        }

        Ok(())
    }
}

fn is_blank(value: &InputValue) -> bool {
    matches!(value, InputValue::Null) || value.as_str() == Some("")
}

impl ValidationRule for CalendarDate {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if field
            .value
            .and_then(InputValue::as_str)
            .is_some_and(is_calendar_moment)
        {
            return Ok(());
        }

        Err(field.reject(UNREADABLE_DATE_MESSAGE))
    }
}

impl ValidationRule for DateFormat {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let matches = field.value.and_then(scalar_text).is_some_and(|text| {
            self.formats.iter().any(|format| {
                Parsed::from_format(format, &text)
                    .and_then(|parsed| parsed.format(format))
                    .is_some_and(|formatted| loosely_equal_strings(&formatted, &text))
            })
        });

        if matches {
            return Ok(());
        }

        let format = self.formats.first().cloned().unwrap_or_default();

        Err(field.reject(
            Message::new("The :attribute field must match the format :format.")
                .with("format", format),
        ))
    }
}

impl ValidationRule for DateComparison {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if self.passes(field) {
            return Ok(());
        }

        let date = if parse(&self.other, &self.timezone).is_some() {
            self.other.clone()
        } else {
            field.other_label(&self.other)
        };

        Err(field.reject(Message::new(self.comparison.message()).with("date", date)))
    }
}

impl DateComparison {
    fn passes(&self, field: &Field<'_>) -> bool {
        let Some(value) = field.value.and_then(scalar_text) else {
            return false;
        };

        if let Some(format) = &self.format {
            return self.passes_with_format(field, format, &value);
        }

        let first = parse(&value, &self.timezone).map(Timestamp::as_second);
        let second = parse(&self.other, &self.timezone)
            .or_else(|| {
                field
                    .get(&self.other)
                    .and_then(scalar_text)
                    .and_then(|other| parse(&other, &self.timezone))
            })
            .map(Timestamp::as_second);

        self.comparison.holds_loosely(first, second)
    }

    fn passes_with_format(&self, field: &Field<'_>, format: &str, value: &str) -> bool {
        let other_format = self.other_format.as_deref().unwrap_or(format);
        let first = self.moment(format, value);
        let mut second = self.moment(other_format, &self.other);

        if second.is_none() {
            let Some(other) = field.get(&self.other).filter(|other| !other.is_null()) else {
                return true;
            };

            second = scalar_text(other).and_then(|other| self.moment(other_format, &other));
        }

        match (first, second) {
            (Some(first), Some(second)) => self.comparison.holds(first.cmp(&second)),
            _ => false,
        }
    }

    fn moment(&self, format: &str, text: &str) -> Option<Timestamp> {
        Parsed::from_format(format, text)
            .and_then(Parsed::to_datetime)
            .and_then(|moment| local_timestamp(moment, &self.timezone))
            .or_else(|| parse(text, &self.timezone))
    }
}

impl Comparison {
    pub(crate) fn of(rule: &str) -> Option<Self> {
        Some(match rule {
            "after" => Self::After,
            "after_or_equal" => Self::AfterOrEqual,
            "before" => Self::Before,
            "before_or_equal" => Self::BeforeOrEqual,
            "date_equals" => Self::Equals,
            _ => return None,
        })
    }

    fn holds(self, order: Ordering) -> bool {
        match self {
            Self::After => order.is_gt(),
            Self::AfterOrEqual => order.is_ge(),
            Self::Before => order.is_lt(),
            Self::BeforeOrEqual => order.is_le(),
            Self::Equals => order.is_eq(),
        }
    }

    fn holds_loosely(self, first: Option<i64>, second: Option<i64>) -> bool {
        match (first, second) {
            (Some(first), Some(second)) => self.holds(first.cmp(&second)),
            _ if matches!(self, Self::Equals) => first.is_none() && second.is_none(),
            _ => {
                let truthy = |timestamp: Option<i64>| timestamp.is_some_and(|value| value != 0);

                self.holds(truthy(first).cmp(&truthy(second)))
            }
        }
    }

    fn message(self) -> &'static str {
        match self {
            Self::After => "The :attribute field must be a date after :date.",
            Self::AfterOrEqual => "The :attribute field must be a date after or equal to :date.",
            Self::Before => "The :attribute field must be a date before :date.",
            Self::BeforeOrEqual => "The :attribute field must be a date before or equal to :date.",
            Self::Equals => "The :attribute field must be a date equal to :date.",
        }
    }
}

pub(crate) fn items(value: Option<&InputValue>) -> Vec<&InputValue> {
    match value {
        Some(InputValue::Array(items)) => items.iter().collect(),
        Some(InputValue::Object(items)) => items.values().collect(),
        Some(value) => vec![value],
        None => Vec::new(),
    }
}

fn scalar_text(value: &InputValue) -> Option<String> {
    match value {
        InputValue::String(text) => Some(text.clone()),
        InputValue::Number(number) => Some(number.as_str().to_owned()),
        _ => None,
    }
}
